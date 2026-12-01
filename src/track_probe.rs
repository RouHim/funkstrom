use crate::library_db::TrackRecord;
use audiotags::Tag;
use log::{debug, warn};
use std::error::Error;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FFPROBE_TIMEOUT: Duration = Duration::from_secs(10);
const FFPROBE_POLL_INTERVAL: Duration = Duration::from_millis(50);
const MAX_LOGGED_WARNINGS: usize = 10;

/// Reads tags and duration from an audio file.
///
/// Holds the resolved `ffprobe` path so a scan does not re-read the environment
/// for every track. `probe` is safe to call from multiple worker threads.
pub struct TrackProbe {
    ffprobe_path: String,
    warnings: WarningCounters,
}

impl Clone for TrackProbe {
    fn clone(&self) -> Self {
        Self {
            ffprobe_path: self.ffprobe_path.clone(),
            // A clone starts a fresh scan: each scan gets its own warning budget.
            warnings: WarningCounters::default(),
        }
    }
}

#[derive(Default)]
struct WarningCounters {
    spawn: AtomicUsize,
    exit: AtomicUsize,
    timeout: AtomicUsize,
}

impl TrackProbe {
    pub fn new() -> Self {
        Self {
            ffprobe_path: resolve_ffprobe_path(),
            warnings: WarningCounters::default(),
        }
    }

    pub fn probe(&self, path: &Path) -> Result<TrackRecord, Box<dyn Error + Send + Sync>> {
        let file_path = path
            .to_str()
            .ok_or_else(|| format!("skipping non-UTF8 path: {:?}", path))?
            .to_string();

        let metadata = fs::metadata(path)?;
        let file_size = metadata.len() as i64;
        let last_modified = metadata.modified()?.duration_since(UNIX_EPOCH)?.as_secs() as i64;

        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
            .to_lowercase();

        let fallback_title = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Unknown")
            .to_string();
        let (title, artist, album) = read_tags(path, fallback_title);

        let duration = self.extract_duration_seconds(path);
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        Ok(TrackRecord {
            file_path,
            title,
            artist,
            album,
            duration_seconds: duration,
            file_size,
            last_modified,
            file_extension: extension,
            created_at: now,
            updated_at: now,
        })
    }

    fn extract_duration_seconds(&self, path: &Path) -> Option<i64> {
        let duration = probe_duration(&self.ffprobe_path, path, FFPROBE_TIMEOUT, &self.warnings);
        debug!("Extracted duration {:?} seconds from {:?}", duration, path);
        duration
    }
}

fn read_tags(path: &Path, fallback_title: String) -> (String, String, String) {
    match Tag::new().read_from_path(path) {
        Ok(tag) => {
            let title = tag.title().map(|s| s.to_string()).unwrap_or(fallback_title);
            let artist = tag
                .artist()
                .map(|s| s.to_string())
                .unwrap_or_else(|| "Unknown Artist".to_string());
            let album = tag
                .album()
                .map(|album| album.title.to_string())
                .unwrap_or_else(|| "Unknown Album".to_string());
            (title, artist, album)
        }
        Err(error) => {
            debug!("Failed to read tags from {:?}: {}", path, error);
            (
                fallback_title,
                "Unknown Artist".to_string(),
                "Unknown Album".to_string(),
            )
        }
    }
}

/// Resolve the `ffprobe` binary: explicit override, then the container location, then `PATH`.
///
/// `ffprobe` is a separate binary from `ffmpeg` and is deliberately not derived
/// from `ffmpeg_path`, so containers and native installs resolve independently.
fn resolve_ffprobe_path() -> String {
    if let Ok(configured) = std::env::var("FFPROBE_PATH") {
        let configured = configured.trim().to_string();
        if !configured.is_empty() {
            return configured;
        }
    }

    let container_ffprobe = "/ffprobe";
    if Path::new(container_ffprobe).exists() {
        return container_ffprobe.to_string();
    }

    "ffprobe".to_string()
}

/// Run ffprobe and return the duration in seconds.
///
/// A hung probe (network mount, broken file) must not block the scan forever, so
/// the child is killed once `timeout` elapses.
fn probe_duration(
    program: &str,
    path: &Path,
    timeout: Duration,
    warnings: &WarningCounters,
) -> Option<i64> {
    let mut command = Command::new(program);
    command
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            log_capped_warning(&warnings.spawn, || {
                format!(
                    "Failed to spawn ffprobe process: {} for {:?} - duration unknown, is ffprobe installed?",
                    error, path
                )
            });
            return None;
        }
    };

    wait_for_duration(&mut child, path, timeout, warnings)
}

fn wait_for_duration(
    child: &mut Child,
    path: &Path,
    timeout: Duration,
    warnings: &WarningCounters,
) -> Option<i64> {
    let deadline = Instant::now() + timeout;

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut stdout = String::new();
                if let Some(mut pipe) = child.stdout.take() {
                    if pipe.read_to_string(&mut stdout).is_err() {
                        return None;
                    }
                }

                if !status.success() {
                    log_capped_warning(&warnings.exit, || {
                        format!(
                            "ffprobe failed with status: {} for {:?} - duration unknown",
                            status, path
                        )
                    });
                    return None;
                }

                return parse_ffprobe_duration(&stdout);
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    log_capped_warning(&warnings.timeout, || {
                        format!(
                            "ffprobe timed out after {:?} for {:?} - duration unknown",
                            timeout, path
                        )
                    });
                    return None;
                }
                std::thread::sleep(FFPROBE_POLL_INTERVAL.min(timeout));
            }
            Err(error) => {
                log_capped_warning(&warnings.exit, || {
                    format!(
                        "Failed to wait for ffprobe for {:?}: {} - duration unknown",
                        path, error
                    )
                });
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn log_capped_warning(counter: &AtomicUsize, message: impl FnOnce() -> String) {
    if counter.fetch_add(1, Ordering::Relaxed) < MAX_LOGGED_WARNINGS {
        warn!("{}", message());
    } else {
        debug!("{}", message());
    }
}

/// Convert `ffprobe -show_entries format=duration` output into whole seconds.
///
/// Returns `None` for anything ffprobe could not measure, so callers can apply
/// the single documented playback fallback instead of persisting a fake duration.
fn parse_ffprobe_duration(stdout: &str) -> Option<i64> {
    let duration_f64 = stdout.trim().parse::<f64>().ok()?;
    if !duration_f64.is_finite() || duration_f64 <= 0.0 {
        return None;
    }
    Some((duration_f64 + 0.5) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn given_ffprobe_stdout_when_parsing_duration_then_rounds_to_nearest_second() {
        assert_eq!(parse_ffprobe_duration("12.4\n"), Some(12));
        assert_eq!(parse_ffprobe_duration("12.6\n"), Some(13));
        assert_eq!(parse_ffprobe_duration("  180.0  "), Some(180));
    }

    #[test]
    fn given_unusable_ffprobe_stdout_when_parsing_duration_then_reports_unknown() {
        assert_eq!(parse_ffprobe_duration(""), None);
        assert_eq!(parse_ffprobe_duration("N/A"), None);
        assert_eq!(parse_ffprobe_duration("0"), None);
        assert_eq!(parse_ffprobe_duration("-5"), None);
        assert_eq!(parse_ffprobe_duration("inf"), None);
    }

    #[test]
    fn given_empty_audio_file_when_probing_then_metadata_falls_back_and_duration_is_unknown() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("song.mp3");
        File::create(&path).unwrap();

        let track = TrackProbe::new().probe(&path).unwrap();

        assert_eq!(track.title, "song");
        assert_eq!(track.artist, "Unknown Artist");
        assert_eq!(track.album, "Unknown Album");
        assert_eq!(track.duration_seconds, None);
        assert_eq!(track.file_size, 0);
        assert_eq!(track.file_extension, "mp3");
        assert_eq!(track.file_path, path.to_str().unwrap());
    }

    #[test]
    fn given_unreadable_audio_file_when_extracting_duration_then_reports_unknown() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("invalid.mp3");
        let mut file = File::create(&test_file).unwrap();
        file.write_all(b"not audio").unwrap();
        drop(file);

        let duration = TrackProbe::new().extract_duration_seconds(&test_file);

        // An unmeasurable file must stay unknown so the single playback fallback
        // in AudioReader handles it and logs, rather than persisting a fake 180s.
        assert_eq!(duration, None);
    }

    #[cfg(unix)]
    #[test]
    fn given_non_utf8_path_when_probing_then_returns_an_explicit_error() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir
            .path()
            .join(OsString::from_vec(b"bad\xff.mp3".to_vec()));
        File::create(&path).unwrap();

        let error = TrackProbe::new().probe(&path).unwrap_err();

        assert!(error.to_string().contains("non-UTF8"));
    }

    #[cfg(unix)]
    #[test]
    fn given_probe_that_exits_when_running_duration_probe_then_reads_stdout() {
        use std::os::unix::fs::PermissionsExt;

        let temp_dir = TempDir::new().unwrap();
        let script = temp_dir.path().join("fake-ffprobe");
        fs::write(&script, "#!/bin/sh\necho 12.4\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

        let duration = probe_duration(
            script.to_str().unwrap(),
            Path::new("unused"),
            Duration::from_secs(2),
            &WarningCounters::default(),
        );

        assert_eq!(duration, Some(12));
    }

    #[cfg(unix)]
    #[test]
    fn given_hung_probe_when_running_duration_probe_then_kills_it_after_timeout() {
        use std::os::unix::fs::PermissionsExt;
        use std::time::Instant;

        let temp_dir = TempDir::new().unwrap();
        let script = temp_dir.path().join("fake-ffprobe");
        fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

        let started = Instant::now();
        let duration = probe_duration(
            script.to_str().unwrap(),
            Path::new("unused"),
            Duration::from_millis(100),
            &WarningCounters::default(),
        );
        let elapsed = started.elapsed();

        assert_eq!(duration, None);
        assert!(
            elapsed < Duration::from_secs(3),
            "probe should be killed, took {:?}",
            elapsed
        );
    }
}
