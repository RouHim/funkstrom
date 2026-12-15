use bytes::Bytes;
use std::time::{Duration, Instant};
use tokio::sync::watch;

use crate::fanout_buffer::{ListenerCursor, SharedFanoutBuffer};
use crate::icy::IcyWriter;
use crate::listeners::{ListenerGuard, Listeners};
use crate::playback_director::TimelineSnapshot;

/// How long a listener may receive no audio before the connection is dropped.
pub(crate) const LISTENER_IDLE_TIMEOUT: Duration = Duration::from_secs(30);

/// How long to wait before polling the ring again when it is empty.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// How much already-buffered audio a new listener receives on connect, so a
/// player can start immediately instead of waiting for the next chunk.
const BURST_CHUNKS: usize = 50;

/// One listener's connection to a stream.
///
/// Owns the cursor into the stream's audio ring, the ICY framing for this
/// connection, the idle timeout, and the listener registration that ends with
/// the connection. Blocks are pulled one batch at a time, so the transport
/// stays outside: the HTTP handler pumps `next_blocks` into a reply stream and
/// a test pumps it directly.
pub(crate) struct ListenerSession {
    buffer: SharedFanoutBuffer,
    cursor: ListenerCursor,
    timeline_rx: watch::Receiver<TimelineSnapshot>,
    icy: Option<IcyWriter>,
    pending_prologue: Option<Bytes>,
    last_data_at: Instant,
    timeout: Duration,
    _guard: ListenerGuard,
}

impl ListenerSession {
    pub(crate) fn new(
        buffer: SharedFanoutBuffer,
        listeners: &Listeners,
        timeline_rx: watch::Receiver<TimelineSnapshot>,
        icy: Option<IcyWriter>,
        timeout: Duration,
    ) -> Result<Self, String> {
        let guard = listeners.acquire();
        let (cursor, pending_prologue) = buffer
            .write()
            .map_err(|e| format!("Failed to lock fanout buffer for new listener: {}", e))?
            .new_listener_cursor(BURST_CHUNKS);

        Ok(Self {
            buffer,
            cursor,
            timeline_rx,
            icy,
            pending_prologue,
            last_data_at: Instant::now(),
            timeout,
            _guard: guard,
        })
    }

    /// The blocks to send next, in order, or `None` once the session is over
    /// because the buffer became unreadable or the listener stalled.
    pub(crate) async fn next_blocks(&mut self) -> Option<Vec<Bytes>> {
        if let Some(prologue) = self.pending_prologue.take() {
            return Some(self.frame(prologue));
        }

        loop {
            let chunk = match self.buffer.read() {
                Ok(buffer) => buffer.read_from_cursor(&mut self.cursor),
                Err(e) => {
                    log::error!("Failed to lock fanout buffer for read: {}", e);
                    return None;
                }
            };

            if let Some(chunk) = chunk {
                self.last_data_at = Instant::now();
                return Some(self.frame(chunk));
            }

            if self.last_data_at.elapsed() > self.timeout {
                log::warn!("No data available for too long, disconnecting client");
                return None;
            }

            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }

    /// Applies ICY framing to a body chunk. The Ogg prologue is body bytes too,
    /// so it must pass through the writer and advance the metadata interval.
    fn frame(&mut self, chunk: Bytes) -> Vec<Bytes> {
        match self.icy.as_mut() {
            Some(writer) => {
                let metadata = self.timeline_rx.borrow().current_metadata.to_icy_metadata();
                writer.push(chunk, &metadata)
            }
            None => vec![chunk],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_metadata::TrackMetadata;
    use crate::fanout_buffer::FanoutBuffer;
    use std::path::PathBuf;

    fn timeline() -> watch::Receiver<TimelineSnapshot> {
        let snapshot = TimelineSnapshot {
            track_path: PathBuf::from("/music/song.mp3"),
            track_index: 0,
            elapsed_in_track_secs: 0.0,
            generation: 0,
            current_metadata: TrackMetadata {
                title: "Title".to_string(),
                artist: "Artist".to_string(),
                album: "Album".to_string(),
                file_path: "/music/song.mp3".to_string(),
            },
        };
        watch::channel(snapshot).1
    }

    fn buffered(chunks: &[&[u8]]) -> SharedFanoutBuffer {
        let mut buffer = FanoutBuffer::new(100, 1_000_000);
        for chunk in chunks {
            buffer.push(Bytes::copy_from_slice(chunk));
        }
        buffer.shared()
    }

    #[tokio::test]
    async fn given_buffered_audio_when_pulling_then_blocks_arrive_in_order() {
        let buffer = buffered(&[b"first", b"second"]);
        let listeners = Listeners::new();
        let mut session =
            ListenerSession::new(buffer, &listeners, timeline(), None, LISTENER_IDLE_TIMEOUT)
                .expect("session should start");

        let first = session.next_blocks().await.expect("first block");
        let second = session.next_blocks().await.expect("second block");

        assert_eq!(&first[..], &[Bytes::from_static(b"first")]);
        assert_eq!(&second[..], &[Bytes::from_static(b"second")]);
    }

    #[tokio::test]
    async fn given_icy_writer_when_pulling_past_metaint_then_metadata_block_arrives() {
        let buffer = buffered(&[&[0u8; 20000]]);
        let listeners = Listeners::new();
        let mut session = ListenerSession::new(
            buffer,
            &listeners,
            timeline(),
            Some(IcyWriter::new(16000, None)),
            LISTENER_IDLE_TIMEOUT,
        )
        .expect("session should start");

        let blocks = session.next_blocks().await.expect("blocks for one chunk");

        assert_eq!(blocks[0].len(), 16000, "audio up to the boundary");
        let metadata = String::from_utf8_lossy(&blocks[1][1..]).to_string();
        assert!(
            metadata.contains("StreamTitle='Artist - Title';"),
            "expected the current track in the metadata block, got: {metadata}"
        );
        assert_eq!(blocks[2].len(), 4000, "audio after the boundary");
    }

    #[tokio::test]
    async fn given_late_listener_when_pulling_then_container_header_arrives_first() {
        let mut buffer = FanoutBuffer::new(100, 1_000_000);
        buffer.push(Bytes::from_static(b"header-and-audio"));
        buffer.install_prologue(Bytes::from_static(b"header"), 0, 0);
        for _ in 0..BURST_CHUNKS + 5 {
            buffer.push(Bytes::from_static(b"audio"));
        }

        let listeners = Listeners::new();
        let mut session = ListenerSession::new(
            buffer.shared(),
            &listeners,
            timeline(),
            None,
            LISTENER_IDLE_TIMEOUT,
        )
        .expect("session should start");

        let prologue = session.next_blocks().await.expect("prologue block");
        let audio = session.next_blocks().await.expect("audio block");

        assert_eq!(prologue, vec![Bytes::from_static(b"header")]);
        assert_eq!(audio, vec![Bytes::from_static(b"audio")]);
    }

    #[tokio::test]
    async fn given_prologue_and_icy_when_pulling_then_prologue_counts_toward_metaint() {
        let mut buffer = FanoutBuffer::new(100, 1_000_000);
        buffer.push(Bytes::from_static(b"header-and-audio"));
        buffer.install_prologue(Bytes::from_static(b"header"), 0, 0);
        for _ in 0..BURST_CHUNKS + 5 {
            buffer.push(Bytes::from_static(b"audio"));
        }

        let listeners = Listeners::new();
        let mut session = ListenerSession::new(
            buffer.shared(),
            &listeners,
            timeline(),
            Some(IcyWriter::new(10, None)),
            LISTENER_IDLE_TIMEOUT,
        )
        .expect("session should start");

        let prologue = session.next_blocks().await.expect("prologue block");
        assert_eq!(prologue, vec![Bytes::from_static(b"header")]);

        let blocks = session.next_blocks().await.expect("audio block");
        assert_eq!(blocks.len(), 3, "audio before the boundary, metadata, rest");
        assert_eq!(blocks[0], Bytes::from_static(b"audi"));
        assert!(
            blocks[1].len() > 1 && blocks[1][0] > 0,
            "the prologue's 6 bytes plus 4 audio bytes must hit metaint=10"
        );
        assert_eq!(blocks[2], Bytes::from_static(b"o"));
    }

    #[tokio::test]
    async fn given_discontinuity_when_listener_connects_then_audio_before_it_is_not_replayed() {
        let buffer = buffered(&[b"before-pause-1", b"before-pause-2"]);
        buffer.write().expect("buffer lock").mark_discontinuity();
        let listeners = Listeners::new();
        let mut session = ListenerSession::new(
            buffer.clone(),
            &listeners,
            timeline(),
            None,
            LISTENER_IDLE_TIMEOUT,
        )
        .expect("session should start");

        buffer
            .write()
            .expect("buffer lock")
            .push(Bytes::from_static(b"live"));

        let blocks = session.next_blocks().await.expect("live block");

        assert_eq!(
            blocks,
            vec![Bytes::from_static(b"live")],
            "a listener that joins after a pause must not hear the buffered pre-pause audio"
        );
    }

    #[tokio::test]
    async fn given_no_audio_when_timeout_elapses_then_session_ends() {
        let buffer = buffered(&[]);
        let listeners = Listeners::new();
        let mut session = ListenerSession::new(
            buffer,
            &listeners,
            timeline(),
            None,
            Duration::from_millis(60),
        )
        .expect("session should start");

        assert!(
            session.next_blocks().await.is_none(),
            "a stalled listener must end its session"
        );
    }

    #[tokio::test]
    async fn given_session_when_dropped_then_listener_count_returns_to_zero() {
        let listeners = Listeners::new();
        let session = ListenerSession::new(
            buffered(&[]),
            &listeners,
            timeline(),
            None,
            LISTENER_IDLE_TIMEOUT,
        )
        .expect("session should start");
        assert_eq!(listeners.count(), 1);

        drop(session);
        assert_eq!(listeners.count(), 0);
    }
}
