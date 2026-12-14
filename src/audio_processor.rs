use bytes::Bytes;
#[cfg(test)]
use crossbeam_channel::unbounded;
use crossbeam_channel::Sender;
use log::{debug, error, info, warn};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::watch;

use crate::audio_metadata::TrackMetadata;
use crate::ffmpeg_process::{
    calculate_backoff_ms, is_url_input, resolve_ffmpeg_path, AudioProcess,
};
use crate::format::Format;
use crate::listeners::Listeners;
use crate::playback_director::TimelineSnapshot;

// Constants for audio processing configuration
const PROCESS_POLL_INTERVAL_MS: u64 = 10; // How often to poll FFmpeg process
const IDLE_GRACE_PERIOD_SECS: u64 = 60;
// Below this elapsed time a finished track carries no usable progress signal,
// so it is retried instead of pinning the encoder to a finished playthrough.
const MIN_FINISHED_ELAPSED_SECS: f64 = 0.1;

/// What the encoder loop hands to the buffer writer.
///
/// Ordering is the point: the writer applies events in the order the encoder
/// produced them, so a discontinuity always lands after the audio that
/// preceded it.
pub(crate) enum AudioEvent {
    Chunk(Bytes),
    /// The encoder stopped or restarted. Audio buffered before this point is
    /// out of sequence with the live stream, so no listener that joins later
    /// may start inside it.
    Discontinuity,
}

pub struct FFmpegProcessor {
    pub(crate) ffmpeg_path: String,
    pub(crate) sample_rate: u32,
    pub(crate) bitrate: u32,
    pub(crate) channels: u8,
    pub(crate) format: Format,
}

impl FFmpegProcessor {
    pub fn new(
        ffmpeg_path: Option<String>,
        sample_rate: u32,
        bitrate: u32,
        channels: u8,
        format: Format,
    ) -> Self {
        let ffmpeg_path = resolve_ffmpeg_path(ffmpeg_path, std::env::var("FFMPEG_PATH").ok());
        debug!("Using FFmpeg executable: {}", ffmpeg_path);

        Self {
            ffmpeg_path,
            sample_rate,
            bitrate,
            channels,
            format,
        }
    }

    pub fn check_ffmpeg_available(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        debug!("Checking FFmpeg availability at: {}", self.ffmpeg_path);

        let output = match Command::new(&self.ffmpeg_path).args(["-version"]).output() {
            Ok(output) => output,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                return Err(format!(
                    "FFmpeg executable '{}' was not found. Configure [server].ffmpeg_path or set FFMPEG_PATH.",
                    self.ffmpeg_path
                )
                .into())
            }
            Err(err) => {
                return Err(format!(
                    "Failed to execute FFmpeg '{}' for startup validation: {}",
                    self.ffmpeg_path, err
                )
                .into())
            }
        };

        if !output.status.success() {
            return Err(format!("FFmpeg not found at path: {}", self.ffmpeg_path).into());
        }

        let version_info = String::from_utf8_lossy(&output.stdout);
        info!(
            "FFmpeg available: {}",
            version_info.lines().next().unwrap_or("Unknown version")
        );

        Ok(())
    }

    fn build_ffmpeg_args(
        &self,
        input: &str,
        seek_offset_secs: Option<f64>,
        metadata: Option<&TrackMetadata>,
    ) -> Vec<String> {
        let codec = self.format.codec();
        let muxer = self.format.muxer();

        let mut args = Vec::new();

        if !is_url_input(input) {
            if let Some(offset) = seek_offset_secs.filter(|offset| *offset > 0.0) {
                args.push("-ss".to_string());
                args.push(offset.to_string());
            }
        }

        args.extend(["-re".to_string(), "-i".to_string(), input.to_string()]);

        // Container formats carry track info in their comment headers; ICY
        // handles the formats that have no comment header to write.
        if let Some(meta) = metadata.filter(|_| self.format.wants_container_tags()) {
            args.push("-metadata".to_string());
            args.push(format!("title={}", meta.title));
            args.push("-metadata".to_string());
            args.push(format!("artist={}", meta.artist));
        }

        args.extend([
            "-vn".to_string(),
            "-f".to_string(),
            muxer.to_string(),
            "-acodec".to_string(),
            codec.to_string(),
            "-ab".to_string(),
            format!("{}k", self.bitrate),
            "-ar".to_string(),
            self.sample_rate.to_string(),
            "-ac".to_string(),
            self.channels.to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-".to_string(),
        ]);

        args
    }

    fn start_conversion_internal(
        &self,
        input: &str,
        seek_offset_secs: Option<f64>,
        metadata: Option<&TrackMetadata>,
    ) -> Result<AudioProcess, Box<dyn std::error::Error + Send + Sync>> {
        debug!("Starting FFmpeg conversion for: {}", input);

        // Only check file existence for local files (not URLs)
        if !is_url_input(input) {
            let path = Path::new(input);
            if !path.exists() {
                return Err(format!("Input file does not exist: {}", input).into());
            }
        }

        let ffmpeg_args = self.build_ffmpeg_args(input, seek_offset_secs, metadata);

        let mut cmd = Command::new(&self.ffmpeg_path);
        cmd.args(&ffmpeg_args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Own process group: stopping the encoder can then reach a wrapper
        // script and its children, not just the direct child.
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }

        debug!("FFmpeg command: {:?}", cmd);

        let child = cmd.spawn()?;

        Ok(AudioProcess::new(child))
    }

    pub fn start_timeline_streaming_service(
        self,
        mut timeline_rx: watch::Receiver<TimelineSnapshot>,
        chunk_tx: Sender<AudioEvent>,
        is_paused: Arc<AtomicBool>,
        listeners: Listeners,
    ) {
        tokio::spawn(async move {
            let mut current_process: Option<AudioProcess> = None;
            let mut current_snapshot = timeline_rx.borrow().clone();
            let mut encoding_track: Option<(PathBuf, u64)> = None;
            // Highest elapsed time seen for the encoding track. The encoder
            // reaches EOF after its startup latency, so a single-track
            // playlist may have wrapped (same path and generation, elapsed
            // reset) before EOF is observed; the wrapped value would make the
            // finished track look like the playthrough still in progress.
            let mut max_encoding_elapsed: f64 = 0.0;
            let mut encoding_stopping = false;
            // A track whose encoder reached EOF while the PlaybackDirector
            // still listed it. Re-encoding it would start a second logical
            // stream for the same song and reset the timeline mid-stream.
            let mut finished: Option<(PathBuf, u64, f64)> = None;
            let mut consecutive_failures: u32 = 0;
            let mut idle_since: Option<Instant> = None;

            let apply_snapshot_update =
                |next_snapshot: TimelineSnapshot,
                 current_snapshot: &mut TimelineSnapshot,
                 current_process: &mut Option<AudioProcess>,
                 encoding_stopping: &mut bool,
                 consecutive_failures: &mut u32| {
                    let should_restart = next_snapshot.generation != current_snapshot.generation
                        || next_snapshot.track_path != current_snapshot.track_path;

                    if should_restart {
                        if let Some(process) = current_process.as_mut() {
                            // Let FFmpeg finish the page it is writing and
                            // close the container; the loop drains the tail.
                            process.request_stop();
                            *encoding_stopping = true;
                        }
                        // Reset consecutive failures on generation change
                        if next_snapshot.generation != current_snapshot.generation {
                            *consecutive_failures = 0;
                        }
                    }

                    *current_snapshot = next_snapshot;
                };

            loop {
                // Idle detection: pause FFmpeg when no listeners
                if listeners.count() == 0 {
                    if idle_since.is_none() {
                        idle_since = Some(Instant::now());
                        info!("No listeners, entering grace period");
                    } else if idle_since
                        .as_ref()
                        .map(|start| start.elapsed().as_secs() > IDLE_GRACE_PERIOD_SECS)
                        .unwrap_or(false)
                    {
                        if let Some(mut process) = current_process.take() {
                            process.request_stop();
                            // Drain the flushed tail into the ring so the
                            // paused stream ends on a page boundary; a
                            // listener that joins later must not inherit a
                            // half-written container page.
                            let mut drained = Vec::new();
                            while let Ok((returned, Ok(Some(chunk)))) =
                                tokio::task::spawn_blocking(move || {
                                    let result = process.read_chunk();
                                    (process, result)
                                })
                                .await
                            {
                                process = returned;
                                drained.push(chunk);
                            }
                            for chunk in drained {
                                if chunk_tx.send(AudioEvent::Chunk(chunk)).is_err() {
                                    break;
                                }
                            }
                        }
                        // The encoder is about to stop at a position the
                        // stream has already left behind. A listener that
                        // connects during the pause must not replay the
                        // buffered tail before the resume seeks to the live
                        // position, so move the listener start past it.
                        if chunk_tx.send(AudioEvent::Discontinuity).is_err() {
                            warn!("Failed to send discontinuity - receiver dropped");
                            break;
                        }
                        encoding_track = None;
                        encoding_stopping = false;
                        is_paused.store(true, Ordering::SeqCst);
                        info!(
                            "No listeners for {}s, pausing FFmpeg processing",
                            IDLE_GRACE_PERIOD_SECS
                        );

                        loop {
                            tokio::select! {
                                _ = listeners.wait_for_first_listener() => {
                                    info!("Listener connected, resuming FFmpeg processing");
                                    break;
                                }
                                result = timeline_rx.changed() => {
                                    match result {
                                        Ok(()) => {
                                            let next_snapshot = timeline_rx.borrow_and_update().clone();
                                            apply_snapshot_update(
                                                next_snapshot,
                                                &mut current_snapshot,
                                                &mut current_process,
                                                &mut encoding_stopping,
                                                &mut consecutive_failures,
                                            );
                                        }
                                        Err(_) => {
                                            debug!("Timeline sender dropped during idle pause, stopping timeline streaming service");
                                            if let Some(process) = current_process.take() {
                                                process.terminate();
                                            }
                                            is_paused.store(false, Ordering::SeqCst);
                                            return;
                                        }
                                    }
                                }
                            }
                        }

                        is_paused.store(false, Ordering::SeqCst);
                        idle_since = None;
                        continue;
                    }
                } else {
                    idle_since = None;
                }

                {
                    let next_snapshot = timeline_rx.borrow_and_update().clone();
                    let generation_changed =
                        next_snapshot.generation != current_snapshot.generation;
                    let track_changed = next_snapshot.track_path != current_snapshot.track_path;
                    if generation_changed || track_changed {
                        apply_snapshot_update(
                            next_snapshot,
                            &mut current_snapshot,
                            &mut current_process,
                            &mut encoding_stopping,
                            &mut consecutive_failures,
                        );
                    }
                }

                is_paused.store(false, Ordering::SeqCst);

                if let Some((encoding_path, encoding_generation)) = encoding_track.as_ref() {
                    if *encoding_path == current_snapshot.track_path
                        && *encoding_generation == current_snapshot.generation
                    {
                        let elapsed = timeline_rx.borrow().elapsed_in_track_secs;
                        if elapsed > max_encoding_elapsed {
                            max_encoding_elapsed = elapsed;
                        }
                    }
                }

                if current_process.is_none() {
                    if let Some((finished_path, finished_generation, finished_elapsed)) =
                        finished.as_ref()
                    {
                        let elapsed_now = timeline_rx.borrow().elapsed_in_track_secs;
                        // Elapsed only grows within a playthrough, so a value
                        // below the observed maximum means the director
                        // wrapped. A finished track that barely played carries
                        // no progress signal and is retried instead.
                        let same_playthrough = current_snapshot.track_path == *finished_path
                            && current_snapshot.generation == *finished_generation
                            && *finished_elapsed > MIN_FINISHED_ELAPSED_SECS
                            && elapsed_now >= *finished_elapsed;
                        if same_playthrough {
                            tokio::time::sleep(tokio::time::Duration::from_millis(
                                PROCESS_POLL_INTERVAL_MS,
                            ))
                            .await;
                            continue;
                        }
                    }
                    finished = None;

                    let track = current_snapshot.track_path.clone();

                    if track.as_os_str().is_empty() {
                        tokio::time::sleep(tokio::time::Duration::from_millis(
                            PROCESS_POLL_INTERVAL_MS,
                        ))
                        .await;
                        continue;
                    }

                    let elapsed = timeline_rx.borrow().elapsed_in_track_secs;
                    let track_str = track.to_string_lossy().to_string();
                    let result = self.start_conversion_internal(
                        &track_str,
                        Some(elapsed),
                        Some(&current_snapshot.current_metadata),
                    );

                    match result {
                        Ok(process) => {
                            debug!(
                                "Started timeline processing track: {:?}, generation: {}, seek: {}",
                                track, current_snapshot.generation, elapsed
                            );
                            current_process = Some(process);
                            encoding_track = Some((track, current_snapshot.generation));
                            max_encoding_elapsed = elapsed;
                            encoding_stopping = false;
                            // A new encoder run starts a new stretch of the
                            // stream. Listeners that join later start here
                            // instead of inside the previous run's tail.
                            if chunk_tx.send(AudioEvent::Discontinuity).is_err() {
                                warn!("Failed to send discontinuity - receiver dropped");
                                break;
                            }
                        }
                        Err(e) => {
                            error!(
                                "Failed to start FFmpeg process for timeline track {:?}: {}",
                                track, e
                            );
                            consecutive_failures += 1;
                        }
                    }
                }

                if let Some(process) = current_process.take() {
                    match tokio::task::spawn_blocking(move || {
                        let mut process = process;
                        let result = process.read_chunk();
                        (process, result)
                    })
                    .await
                    {
                        Ok((process, Ok(Some(chunk)))) => {
                            current_process = Some(process);

                            if chunk_tx.send(AudioEvent::Chunk(chunk)).is_err() {
                                warn!("Failed to send audio chunk - receiver dropped");
                                break;
                            }
                            consecutive_failures = 0;
                        }
                        Ok((_process, Ok(None))) => {
                            let stopped = encoding_stopping;
                            encoding_stopping = false;
                            let track = encoding_track.take().unwrap_or_else(|| {
                                (
                                    current_snapshot.track_path.clone(),
                                    current_snapshot.generation,
                                )
                            });
                            info!(
                                "Timeline track completed: {:?}, generation: {}",
                                track.0, track.1
                            );
                            // A URL is reopened on EOF: liveset programs and
                            // network sources are meant to be reconnected,
                            // while a local file that ended is waiting for the
                            // PlaybackDirector to advance.
                            let is_url = is_url_input(&track.0.to_string_lossy());
                            let elapsed_at_eof = timeline_rx.borrow().elapsed_in_track_secs;
                            finished = (!stopped && !is_url).then(|| {
                                (track.0, track.1, elapsed_at_eof.max(max_encoding_elapsed))
                            });
                            consecutive_failures = 0;
                        }
                        Ok((_process, Err(e))) => {
                            encoding_track = None;
                            if encoding_stopping {
                                encoding_stopping = false;
                                info!("Timeline track stopped for a track change");
                                consecutive_failures = 0;
                            } else {
                                let error_message = e.to_string();
                                if error_message.contains("non-zero status") {
                                    error!(
                                        "FFmpeg process failed for timeline track {:?}: {}",
                                        current_snapshot.track_path, error_message
                                    );
                                } else {
                                    error!("Error reading from FFmpeg process: {}", error_message);
                                }
                                consecutive_failures += 1;
                            }
                        }
                        Err(e) => {
                            error!("spawn_blocking panicked reading audio chunk: {}", e);
                            current_process = None;
                            encoding_track = None;
                            encoding_stopping = false;
                            consecutive_failures += 1;
                        }
                    }
                }

                let delay_ms = if consecutive_failures > 0 {
                    calculate_backoff_ms(consecutive_failures)
                } else {
                    PROCESS_POLL_INTERVAL_MS
                };

                if consecutive_failures > 0 {
                    tokio::select! {
                        _ = tokio::time::sleep(tokio::time::Duration::from_millis(delay_ms)) => {}
                        changed = timeline_rx.changed() => {
                            match changed {
                                Ok(()) => {
                                    let next_snapshot = timeline_rx.borrow_and_update().clone();
                                    apply_snapshot_update(
                                        next_snapshot,
                                        &mut current_snapshot,
                                        &mut current_process,
                                        &mut encoding_stopping,
                                        &mut consecutive_failures,
                                    );
                                }
                                Err(_) => {
                                    debug!("Timeline sender dropped, stopping timeline streaming service");
                                    break;
                                }
                            }
                        }
                    }
                } else {
                    tokio::time::sleep(tokio::time::Duration::from_millis(delay_ms)).await;
                }
            }

            if let Some(process) = current_process.take() {
                process.terminate();
            }
            is_paused.store(false, Ordering::SeqCst);
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::audio_metadata::TrackMetadata;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::time::Duration;
    use tempfile::tempdir;
    use tokio::sync::watch;

    fn snapshot_with(track: &str, generation: u64) -> TimelineSnapshot {
        TimelineSnapshot {
            track_path: PathBuf::from(track),
            track_index: 0,
            elapsed_in_track_secs: 0.0,
            generation,
            current_metadata: TrackMetadata::default(),
        }
    }

    fn snapshot_with_elapsed(track: &str, generation: u64, elapsed: f64) -> TimelineSnapshot {
        TimelineSnapshot {
            elapsed_in_track_secs: elapsed,
            ..snapshot_with(track, generation)
        }
    }

    /// Pulls the next audio chunk, skipping the discontinuity markers the
    /// encoder emits when it starts a run.
    async fn next_audio_chunk(
        rx: &crossbeam_channel::Receiver<AudioEvent>,
        timeout: Duration,
    ) -> Option<Bytes> {
        let rx = rx.clone();
        tokio::task::spawn_blocking(move || {
            let deadline = Instant::now() + timeout;
            loop {
                let remaining = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(remaining) {
                    Ok(AudioEvent::Chunk(bytes)) => return Some(bytes),
                    Ok(AudioEvent::Discontinuity) => continue,
                    Err(_) => return None,
                }
            }
        })
        .await
        .ok()
        .flatten()
    }

    pub(crate) fn create_fake_ffmpeg_script(script_body: &str) -> (tempfile::TempDir, String) {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        let dir = tempdir().expect("temporary directory should be created");
        let path = dir.path().join("fake-ffmpeg.sh");
        fs::write(&path, script_body).expect("fake ffmpeg script should be written");
        let mut permissions = fs::metadata(&path)
            .expect("fake ffmpeg script metadata should be readable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions)
            .expect("fake ffmpeg script should be marked executable");
        let script_path = path.to_string_lossy().to_string();
        (dir, script_path)
    }

    #[test]
    fn given_local_input_with_seek_when_building_ffmpeg_args_then_places_ss_before_re_and_i() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Mp3);
        let args = processor.build_ffmpeg_args("/tmp/song.mp3", Some(12.5), None);

        let ss_index = args
            .iter()
            .position(|arg| arg == "-ss")
            .expect("-ss must exist for local files with seek");
        let re_index = args
            .iter()
            .position(|arg| arg == "-re")
            .expect("-re must exist");
        let i_index = args
            .iter()
            .position(|arg| arg == "-i")
            .expect("-i must exist");

        assert!(ss_index < re_index);
        assert!(re_index < i_index);
        assert_eq!(args[ss_index + 1], "12.5");
    }

    #[test]
    fn given_url_input_with_seek_when_building_ffmpeg_args_then_omits_ss_and_keeps_re_before_i() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Mp3);
        let args = processor.build_ffmpeg_args("https://example.com/stream.mp3", Some(42.0), None);

        assert!(!args.iter().any(|arg| arg == "-ss"));

        let re_index = args
            .iter()
            .position(|arg| arg == "-re")
            .expect("-re must exist");
        let i_index = args
            .iter()
            .position(|arg| arg == "-i")
            .expect("-i must exist");
        assert!(re_index < i_index);
    }

    #[test]
    fn given_local_input_without_seek_when_building_ffmpeg_args_then_omits_ss() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Mp3);
        let args = processor.build_ffmpeg_args("/tmp/song.mp3", None, None);
        assert!(!args.iter().any(|arg| arg == "-ss"));
    }

    #[test]
    fn given_zero_or_negative_seek_when_building_ffmpeg_args_then_omits_ss() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Mp3);
        let args_zero = processor.build_ffmpeg_args("/tmp/song.mp3", Some(0.0), None);
        let args_negative = processor.build_ffmpeg_args("/tmp/song.mp3", Some(-1.0), None);

        assert!(!args_zero.iter().any(|arg| arg == "-ss"));
        assert!(!args_negative.iter().any(|arg| arg == "-ss"));
    }

    #[test]
    fn given_audio_conversion_when_building_ffmpeg_args_then_disables_video_streams() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Mp3);
        let args = processor.build_ffmpeg_args("/tmp/song.flac", None, None);
        assert!(args.iter().any(|arg| arg == "-vn"));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_timeline_snapshot_when_processing_then_ffmpeg_streams_chunks() {
        let (_temp_dir, fake_ffmpeg_path) = create_fake_ffmpeg_script(
            r#"#!/bin/sh
printf 'audio'
exit 0
"#,
        );

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/ungated-stream", 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        let received = next_audio_chunk(&chunk_rx, Duration::from_millis(300)).await;
        drop(timeline_tx);

        assert!(
            received.is_some(),
            "expected timeline processing to stream audio chunks"
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_encoder_start_when_processing_then_discontinuity_precedes_audio() {
        let (_temp_dir, fake_ffmpeg_path) = create_fake_ffmpeg_script(
            r#"#!/bin/sh
printf 'audio'
exit 0
"#,
        );

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/stream-after-pause", 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        let first =
            tokio::task::spawn_blocking(move || chunk_rx.recv_timeout(Duration::from_millis(300)))
                .await
                .expect("blocking receiver task should join successfully");
        drop(timeline_tx);

        assert!(
            matches!(first, Ok(AudioEvent::Discontinuity)),
            "the first encoder run must announce its start before any audio"
        );
    }

    fn create_start_logging_ffmpeg_script(log: &Path, body: &str) -> (tempfile::TempDir, String) {
        let log_path = log.display().to_string().replace('\'', "'\\''");
        create_fake_ffmpeg_script(&format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n{body}",
            log_path
        ))
    }

    fn recorded_starts(log: &Path) -> usize {
        std::fs::read_to_string(log)
            .map(|text| text.lines().count())
            .unwrap_or(0)
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_track_reaches_eof_when_timeline_still_lists_it_then_it_is_not_encoded_again() {
        let log_dir = tempdir().expect("temporary directory should be created");
        let log = log_dir.path().join("starts.log");
        let (_script_dir, fake_ffmpeg_path) =
            create_start_logging_ffmpeg_script(&log, "printf 'audio'\nexit 0\n");

        let track = log_dir.path().join("track.mp3");
        std::fs::write(&track, b"audio").expect("track file should be written");
        let track = track.to_string_lossy().to_string();

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        // A playthrough with recorded progress: an elapsed time near zero
        // carries no evidence either way, so the track would be retried.
        let (timeline_tx, timeline_rx) = watch::channel(snapshot_with_elapsed(&track, 0, 30.0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        tokio::time::sleep(Duration::from_millis(300)).await;

        assert_eq!(
            recorded_starts(&log),
            1,
            "a local track that reached EOF must not be started again while the timeline still lists it"
        );

        drop(timeline_tx);
        drop(chunk_rx);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_url_track_reaches_eof_when_timeline_still_lists_it_then_it_is_reopened() {
        let log_dir = tempdir().expect("temporary directory should be created");
        let log = log_dir.path().join("starts.log");
        let (_script_dir, fake_ffmpeg_path) =
            create_start_logging_ffmpeg_script(&log, "printf 'audio'\nexit 0\n");

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/liveset", 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        tokio::time::sleep(Duration::from_millis(300)).await;

        assert!(
            recorded_starts(&log) >= 2,
            "a network source that reached EOF must be reopened, got {} start(s)",
            recorded_starts(&log)
        );

        drop(timeline_tx);
        drop(chunk_rx);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_finished_track_rewound_by_timeline_then_it_is_encoded_again() {
        let log_dir = tempdir().expect("temporary directory should be created");
        let log = log_dir.path().join("starts.log");
        let (_script_dir, fake_ffmpeg_path) =
            create_start_logging_ffmpeg_script(&log, "sleep 0.15\nprintf 'audio'\nexit 0\n");

        let track = log_dir.path().join("loop.mp3");
        std::fs::write(&track, b"audio").expect("track file should be written");
        let track = track.to_string_lossy().to_string();

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) = watch::channel(snapshot_with(&track, 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        timeline_tx
            .send(snapshot_with_elapsed(&track, 0, 5.0))
            .expect("progress snapshot should be delivered");
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(
            recorded_starts(&log),
            1,
            "the finished track must stay idle until the timeline advances"
        );

        // A single-track playlist advances to the same path; the elapsed time
        // reset is what identifies the new playthrough.
        timeline_tx
            .send(snapshot_with_elapsed(&track, 0, 0.1))
            .expect("rewound snapshot should be delivered");
        // The new playthrough records progress too; a second EOF at the bare
        // restart position would look retryable rather than finished.
        tokio::time::sleep(Duration::from_millis(50)).await;
        timeline_tx
            .send(snapshot_with_elapsed(&track, 0, 1.0))
            .expect("new playthrough progress should be delivered");
        tokio::time::sleep(Duration::from_millis(300)).await;

        assert_eq!(
            recorded_starts(&log),
            2,
            "a track restarted from the beginning must be encoded again"
        );

        drop(timeline_tx);
        drop(chunk_rx);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_single_track_wrapped_while_encoder_running_then_it_is_encoded_again() {
        let log_dir = tempdir().expect("temporary directory should be created");
        let log = log_dir.path().join("starts.log");
        let (_script_dir, fake_ffmpeg_path) = create_start_logging_ffmpeg_script(
            &log,
            "for _ in 1 2 3 4 5 6; do sleep 0.25; printf 'audio'; done\nexit 0\n",
        );

        let track = log_dir.path().join("loop.mp3");
        std::fs::write(&track, b"audio").expect("track file should be written");
        let track = track.to_string_lossy().to_string();

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) = watch::channel(snapshot_with(&track, 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        // The director advances while the encoder is still running. The
        // fake encoder emits a chunk every 250 ms, so the poll loop sees the
        // progress snapshot well before the wrap arrives.
        tokio::time::sleep(Duration::from_millis(600)).await;
        timeline_tx
            .send(snapshot_with_elapsed(&track, 0, 8.0))
            .expect("progress snapshot should be delivered");

        // The single-track playlist wraps at the wall-clock duration, which
        // beats the encoder's EOF, so the same path and generation arrive
        // with the elapsed time already reset.
        tokio::time::sleep(Duration::from_millis(500)).await;
        timeline_tx
            .send(snapshot_with_elapsed(&track, 0, 0.05))
            .expect("rewound snapshot should be delivered");

        tokio::time::sleep(Duration::from_millis(900)).await;

        assert_eq!(
            recorded_starts(&log),
            2,
            "a track wrapped by the timeline before the encoder reached EOF must be encoded again"
        );

        drop(timeline_tx);
        drop(chunk_rx);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_track_change_when_stopping_then_flushed_tail_precedes_the_next_track() {
        let (_temp_dir, fake_ffmpeg_path) = create_fake_ffmpeg_script(
            r#"#!/bin/sh
case "$*" in
  *second*)
    printf 'second'
    exit 0
    ;;
esac
printf 'first'
trap 'printf "tail"; exit 0' TERM
while :; do sleep 0.02; done
"#,
        );

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/first", 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        let first = next_audio_chunk(&chunk_rx, Duration::from_secs(2))
            .await
            .expect("first track must produce audio");
        assert_eq!(&first[..], b"first");

        timeline_tx
            .send(snapshot_with("https://example.com/second", 0))
            .expect("track change should be delivered");

        let mut received = Vec::new();
        for _ in 0..4 {
            if let Some(chunk) = next_audio_chunk(&chunk_rx, Duration::from_secs(2)).await {
                received.extend_from_slice(&chunk);
                if received.windows(6).any(|window| window == b"second") {
                    break;
                }
            }
        }

        assert!(
            received.windows(4).any(|window| window == b"tail"),
            "the stopping encoder must flush its tail into the stream, got {:?}",
            String::from_utf8_lossy(&received)
        );
        let tail_at = received
            .windows(4)
            .position(|window| window == b"tail")
            .expect("tail position");
        let second_at = received
            .windows(6)
            .position(|window| window == b"second")
            .expect("second track position");
        assert!(
            tail_at < second_at,
            "the previous track's tail must arrive before the next track starts"
        );

        drop(timeline_tx);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_encoder_ignoring_sigterm_when_track_changes_then_next_track_still_starts() {
        let (_temp_dir, fake_ffmpeg_path) = create_fake_ffmpeg_script(
            r#"#!/bin/sh
case "$*" in
  *second*)
    printf 'second'
    exit 0
    ;;
esac
trap '' TERM
printf 'first'
while :; do sleep 0.02; done
"#,
        );

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/first", 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        let first = next_audio_chunk(&chunk_rx, Duration::from_secs(5))
            .await
            .expect("first track must produce audio");
        assert_eq!(&first[..], b"first");

        timeline_tx
            .send(snapshot_with("https://example.com/second", 0))
            .expect("track change should be delivered");

        let mut received = Vec::new();
        for _ in 0..8 {
            if let Some(chunk) = next_audio_chunk(&chunk_rx, Duration::from_secs(5)).await {
                received.extend_from_slice(&chunk);
                if received.windows(6).any(|window| window == b"second") {
                    break;
                }
            }
        }

        assert!(
            received.windows(6).any(|window| window == b"second"),
            "an encoder that ignores SIGTERM must be killed so the next track starts, got {:?}",
            String::from_utf8_lossy(&received)
        );

        drop(timeline_tx);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_ffmpeg_fails_when_generation_changes_then_consecutive_failures_resets() {
        let (_temp_dir, fake_ffmpeg_path) = create_fake_ffmpeg_script(
            r#"#!/bin/sh
for arg in "$@"; do
  case "$arg" in
    *ok-stream*)
      printf 'audio'
      exit 0
      ;;
  esac
done
exit 1
"#,
        );

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/failing-stream", 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(timeline_rx, chunk_tx, is_paused, listeners);

        tokio::time::sleep(Duration::from_millis(100)).await;

        timeline_tx
            .send(snapshot_with("", 1))
            .expect("first generation change should be delivered");

        tokio::time::sleep(Duration::from_millis(30)).await;

        timeline_tx
            .send(snapshot_with("https://example.com/ok-stream", 2))
            .expect("second generation change should be delivered");

        let received = next_audio_chunk(&chunk_rx, Duration::from_millis(350)).await;
        drop(timeline_tx);

        assert!(
            received.is_some(),
            "expected generation change to reset failure backoff so next track starts quickly"
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_no_listeners_when_processing_then_is_paused_stays_false() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/stream", 0));
        let (chunk_tx, _chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();

        processor.start_timeline_streaming_service(
            timeline_rx,
            chunk_tx,
            Arc::clone(&is_paused),
            listeners,
        );

        tokio::time::sleep(Duration::from_millis(80)).await;
        drop(timeline_tx);

        assert!(
            !is_paused.load(Ordering::SeqCst),
            "expected is_paused to stay false when no listeners are connected"
        );
    }

    // --- FFmpeg metadata passthrough tests ---

    fn test_metadata() -> TrackMetadata {
        TrackMetadata {
            title: "Test Song".to_string(),
            artist: "Test Artist".to_string(),
            album: "Test Album".to_string(),
            file_path: "/tmp/test.mp3".to_string(),
        }
    }

    #[test]
    fn given_ogg_format_with_metadata_when_building_args_then_includes_metadata_tags() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Ogg);
        let metadata = test_metadata();
        let args = processor.build_ffmpeg_args("/tmp/song.flac", None, Some(&metadata));

        // Should contain -metadata title=... and -metadata artist=...
        let meta_indices: Vec<usize> = args
            .iter()
            .enumerate()
            .filter(|(_, arg)| *arg == "-metadata")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(meta_indices.len(), 2, "expected two -metadata args for OGG");
        assert_eq!(args[meta_indices[0] + 1], "title=Test Song");
        assert_eq!(args[meta_indices[1] + 1], "artist=Test Artist");
        // Metadata should appear before the codec/muxer args
        assert!(meta_indices[0] < args.iter().position(|a| a == "-acodec").unwrap());
    }

    #[test]
    fn given_ogg_format_when_building_args_then_uses_vorbis_encoder_and_ogg_muxer() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Ogg);
        let args = processor.build_ffmpeg_args("/tmp/song.flac", None, None);

        let muxer = args
            .iter()
            .position(|a| a == "-f")
            .map(|i| args[i + 1].as_str());
        let codec = args
            .iter()
            .position(|a| a == "-acodec")
            .map(|i| args[i + 1].as_str());
        assert_eq!(
            muxer,
            Some("ogg"),
            "ogg streams must not fall back to the mp3 muxer"
        );
        assert_eq!(codec, Some("libvorbis"));
    }

    #[test]
    fn given_mp3_format_with_metadata_when_building_args_then_excludes_metadata_tags() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Mp3);
        let metadata = test_metadata();
        let args = processor.build_ffmpeg_args("/tmp/song.mp3", None, Some(&metadata));

        assert!(
            !args.iter().any(|a| a == "-metadata"),
            "MP3 format should not include -metadata args"
        );
    }

    #[test]
    fn given_aac_format_with_metadata_when_building_args_then_excludes_metadata_tags() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Aac);
        let metadata = test_metadata();
        let args = processor.build_ffmpeg_args("/tmp/song.aac", None, Some(&metadata));

        assert!(
            !args.iter().any(|a| a == "-metadata"),
            "AAC format should not include -metadata args"
        );
    }

    #[test]
    fn given_ogg_format_without_metadata_when_building_args_then_excludes_metadata_tags() {
        let processor = FFmpegProcessor::new(None, 48000, 192, 2, Format::Ogg);
        let args = processor.build_ffmpeg_args("/tmp/song.flac", None, None);

        assert!(
            !args.iter().any(|a| a == "-metadata"),
            "No -metadata args when metadata is None"
        );
    }
    // --- Idle detection tests ---

    #[tokio::test(flavor = "current_thread")]
    async fn given_listeners_present_when_processing_then_idle_detection_is_noop() {
        // With a listener present, idle detection should never engage.
        let (_temp_dir, fake_ffmpeg_path) = create_fake_ffmpeg_script(
            r#"#!/bin/sh
printf 'audio'
exit 0
"#,
        );

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/active-stream", 0));
        let (chunk_tx, chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new();
        let _listener = listeners.acquire(); // Listeners present

        processor.start_timeline_streaming_service(
            timeline_rx,
            chunk_tx,
            Arc::clone(&is_paused),
            listeners,
        );

        // Use try_recv loop instead of spawn_blocking so the current_thread runtime
        // can poll the streaming task between attempts.
        let recv_result = loop {
            match chunk_rx.try_recv() {
                Ok(AudioEvent::Chunk(chunk)) => break Ok(chunk),
                Ok(AudioEvent::Discontinuity) => {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                Err(crossbeam_channel::TryRecvError::Empty) => {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    break Err(());
                }
            }
        };
        drop(timeline_tx);

        assert!(
            recv_result.is_ok(),
            "expected audio to stream normally when listeners are present"
        );
        assert!(
            !is_paused.load(Ordering::SeqCst),
            "is_paused should never become true when listeners are present"
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn given_no_listeners_when_grace_period_not_expired_then_is_paused_stays_false() {
        // With no listeners but the grace period not expired, is_paused stays false.
        let (_temp_dir, fake_ffmpeg_path) = create_fake_ffmpeg_script(
            r#"#!/bin/sh
printf 'audio'
exit 0
"#,
        );

        let processor = FFmpegProcessor::new(Some(fake_ffmpeg_path), 48000, 192, 2, Format::Mp3);
        let (timeline_tx, timeline_rx) =
            watch::channel(snapshot_with("https://example.com/idle-grace-stream", 0));
        let (chunk_tx, _chunk_rx) = unbounded::<AudioEvent>();
        let is_paused = Arc::new(AtomicBool::new(false));
        let listeners = Listeners::new(); // No listeners

        processor.start_timeline_streaming_service(
            timeline_rx,
            chunk_tx,
            Arc::clone(&is_paused),
            listeners,
        );

        // Wait well under the 60s grace period
        tokio::time::sleep(Duration::from_millis(200)).await;
        drop(timeline_tx);

        assert!(
            !is_paused.load(Ordering::SeqCst),
            "is_paused should stay false before grace period expires"
        );
    }
}
