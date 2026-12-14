use bytes::Bytes;
use std::collections::VecDeque;
use std::sync::{Arc, RwLock};

pub const DEFAULT_MAX_CHUNKS: usize = 1000;
pub const DEFAULT_MAX_BYTES: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct ListenerCursor {
    pub next_seq: u64,
}

/// Canonical codec header pages of the stream, kept after they scroll out of
/// the ring so a listener that joins later can still decode the stream.
#[derive(Debug, Clone)]
pub struct StreamPrologue {
    bytes: Bytes,
    start_seq: u64,
    end_seq: u64,
}

#[derive(Debug)]
pub struct FanoutBuffer {
    pub ring: VecDeque<(u64, Bytes)>,
    pub next_seq: u64,
    pub oldest_seq: u64,
    pub max_chunks: usize,
    pub max_bytes: usize,
    pub current_bytes: usize,
    prologue: Option<StreamPrologue>,
    /// Write head at the last encoder discontinuity. A listener that joins
    /// later must not start before it: the audio between a pause and the
    /// encoder's resume (or between two encoder runs) is out of sequence with
    /// what the stream plays live. Existing listeners keep their cursors and
    /// stay untouched.
    min_listener_seq: u64,
}

pub type SharedFanoutBuffer = Arc<RwLock<FanoutBuffer>>;

impl Default for FanoutBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CHUNKS, DEFAULT_MAX_BYTES)
    }
}

impl FanoutBuffer {
    pub fn new(max_chunks: usize, max_bytes: usize) -> Self {
        Self {
            ring: VecDeque::with_capacity(max_chunks),
            next_seq: 0,
            oldest_seq: 0,
            max_chunks,
            max_bytes,
            current_bytes: 0,
            prologue: None,
            min_listener_seq: 0,
        }
    }

    /// Marks the current write head as the earliest position a listener that
    /// joins from now on may start at.
    ///
    /// The encoder pauses between the idle grace period and the first new
    /// listener, and every track change starts a fresh encoder run. Audio
    /// buffered before that point is not where the stream is live, so a new
    /// listener must not replay it. Listeners that are already connected keep
    /// their cursors; only the starting point of future listeners moves.
    pub fn mark_discontinuity(&mut self) {
        self.min_listener_seq = self.next_seq;
    }

    pub fn push(&mut self, data: Bytes) {
        if self.max_chunks == 0 || self.max_bytes == 0 {
            self.ring.clear();
            self.current_bytes = 0;
            self.oldest_seq = self.next_seq;
            return;
        }

        if data.len() > self.max_bytes {
            log::warn!(
                "Dropped chunk larger than max_bytes: chunk={} max_bytes={}",
                data.len(),
                self.max_bytes
            );
            return;
        }

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.current_bytes += data.len();
        self.ring.push_back((seq, data));

        while self.ring.len() > self.max_chunks || self.current_bytes > self.max_bytes {
            if let Some((evicted_seq, evicted)) = self.ring.pop_front() {
                self.current_bytes = self.current_bytes.saturating_sub(evicted.len());
                self.oldest_seq = evicted_seq.saturating_add(1);
            } else {
                break;
            }
        }

        if let Some((front_seq, _)) = self.ring.front() {
            self.oldest_seq = *front_seq;
        } else {
            self.oldest_seq = self.next_seq;
        }
    }

    pub fn read_from_cursor(&self, cursor: &mut ListenerCursor) -> Option<Bytes> {
        if cursor.next_seq < self.oldest_seq {
            log::warn!(
                "Listener cursor fell behind and was snapped forward: cursor_seq={} oldest_seq={}",
                cursor.next_seq,
                self.oldest_seq
            );
            cursor.next_seq = self.oldest_seq;
        }

        if cursor.next_seq >= self.next_seq {
            return None;
        }

        let offset = cursor.next_seq.saturating_sub(self.oldest_seq) as usize;
        let chunk = self
            .ring
            .get(offset)
            .map(|(seq, bytes)| {
                cursor.next_seq = seq.saturating_add(1);
                bytes.clone()
            })
            .or_else(|| {
                self.ring.iter().find_map(|(seq, bytes)| {
                    if *seq >= cursor.next_seq {
                        cursor.next_seq = seq.saturating_add(1);
                        Some(bytes.clone())
                    } else {
                        None
                    }
                })
            });

        if chunk.is_none() {
            cursor.next_seq = self.next_seq;
        }

        chunk
    }

    /// Remembers the canonical container header that started in ring chunk
    /// `start_seq` and completed in `end_seq`.
    ///
    /// MP3 and AAC frames are self-synchronising, so a listener may join at any
    /// byte. Ogg containers are not: the codec header pages are only valid as
    /// a prefix of the stream and are gone from the ring shortly after.
    /// Keeping them here lets a listener that joins later still decode the
    /// stream.
    pub fn install_prologue(&mut self, header: Bytes, start_seq: u64, end_seq: u64) {
        if header.is_empty() {
            return;
        }
        self.prologue = Some(StreamPrologue {
            bytes: header,
            start_seq,
            end_seq,
        });
    }

    /// Cursor for a listener that just connected, plus the header it must
    /// receive before the ring content because it joins after the stream
    /// began.
    pub fn new_listener_cursor(&self, burst_chunks: usize) -> (ListenerCursor, Option<Bytes>) {
        let mut cursor = self.new_cursor_with_burst(burst_chunks);
        let Some(prologue) = self.prologue.as_ref() else {
            return (cursor, None);
        };
        if cursor.next_seq <= prologue.start_seq {
            // The ring still holds the first chunk of the stream, so the
            // header arrives in band and must not be repeated. Start there:
            // earlier chunks cannot be part of this stream.
            cursor.next_seq = prologue.start_seq;
            return (cursor, None);
        }
        // Skip any chunks that carry only a fragment of the header we are
        // about to send; starting after them keeps the stream well-formed.
        cursor.next_seq = cursor.next_seq.max(prologue.end_seq.saturating_add(1));
        (cursor, Some(prologue.bytes.clone()))
    }

    #[cfg(test)]
    pub fn new_cursor(&self) -> ListenerCursor {
        ListenerCursor {
            next_seq: self.next_seq,
        }
    }

    pub fn new_cursor_with_burst(&self, burst_chunks: usize) -> ListenerCursor {
        let burst_start = self.next_seq.saturating_sub(burst_chunks as u64);
        ListenerCursor {
            next_seq: burst_start.max(self.oldest_seq).max(self.min_listener_seq),
        }
    }

    pub fn shared(self) -> SharedFanoutBuffer {
        Arc::new(RwLock::new(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn bytes(s: &str) -> Bytes {
        Bytes::from(s.to_string())
    }

    #[test]
    fn given_empty_fanout_buffer_when_pushing_chunk_then_sequence_is_incremented() {
        let mut buffer = FanoutBuffer::new(10, 1024);

        buffer.push(bytes("a"));

        assert_eq!(buffer.next_seq, 1);
        assert_eq!(buffer.oldest_seq, 0);
        assert_eq!(buffer.ring.len(), 1);
    }

    #[test]
    fn given_two_cursors_when_reading_then_both_receive_same_data_non_destructively() {
        let mut buffer = FanoutBuffer::new(10, 1024);
        buffer.push(bytes("chunk-1"));
        buffer.push(bytes("chunk-2"));

        let mut cursor_a = ListenerCursor { next_seq: 0 };
        let mut cursor_b = ListenerCursor { next_seq: 0 };

        assert_eq!(
            buffer.read_from_cursor(&mut cursor_a),
            Some(bytes("chunk-1"))
        );
        assert_eq!(
            buffer.read_from_cursor(&mut cursor_b),
            Some(bytes("chunk-1"))
        );
        assert_eq!(
            buffer.read_from_cursor(&mut cursor_a),
            Some(bytes("chunk-2"))
        );
        assert_eq!(
            buffer.read_from_cursor(&mut cursor_b),
            Some(bytes("chunk-2"))
        );
    }

    #[test]
    fn given_full_fanout_buffer_when_pushing_more_then_oldest_chunk_is_evicted() {
        let mut buffer = FanoutBuffer::new(3, 1024);
        buffer.push(bytes("1"));
        buffer.push(bytes("2"));
        buffer.push(bytes("3"));
        buffer.push(bytes("4"));

        assert_eq!(buffer.ring.len(), 3);
        assert_eq!(buffer.oldest_seq, 1);

        let mut cursor = ListenerCursor { next_seq: 1 };
        assert_eq!(buffer.read_from_cursor(&mut cursor), Some(bytes("2")));
    }

    #[test]
    fn given_slow_cursor_behind_oldest_when_reading_then_cursor_snaps_forward() {
        let mut buffer = FanoutBuffer::new(2, 1024);
        buffer.push(bytes("1"));
        buffer.push(bytes("2"));
        buffer.push(bytes("3"));

        let mut cursor = ListenerCursor { next_seq: 0 };

        assert_eq!(buffer.read_from_cursor(&mut cursor), Some(bytes("2")));
        assert_eq!(cursor.next_seq, 2);
    }

    #[test]
    fn given_header_outside_burst_when_creating_listener_cursor_then_prologue_is_returned() {
        let mut buffer = FanoutBuffer::new(100, 1024 * 1024);
        buffer.push(bytes("header-and-audio"));
        buffer.install_prologue(bytes("header"), 0, 0);
        for _ in 0..10 {
            buffer.push(bytes("audio"));
        }

        let (cursor, prologue) = buffer.new_listener_cursor(2);

        assert_eq!(prologue, Some(bytes("header")));
        assert_eq!(cursor.next_seq, 9);
    }

    #[test]
    fn given_burst_still_reaches_run_start_when_creating_listener_cursor_then_no_prologue() {
        let mut buffer = FanoutBuffer::new(100, 1024 * 1024);
        buffer.push(bytes("header-and-audio"));
        buffer.install_prologue(bytes("header"), 0, 0);

        let (cursor, prologue) = buffer.new_listener_cursor(50);

        assert_eq!(prologue, None);
        assert_eq!(cursor.next_seq, 0);
    }

    #[test]
    fn given_burst_reaching_into_previous_run_when_creating_listener_cursor_then_starts_at_current_run(
    ) {
        let mut buffer = FanoutBuffer::new(100, 1024 * 1024);
        for _ in 0..5 {
            buffer.push(bytes("old-run-audio"));
        }
        buffer.push(bytes("new-header"));
        buffer.install_prologue(bytes("new-header"), 5, 5);
        for _ in 0..10 {
            buffer.push(bytes("new-run-audio"));
        }

        let (cursor, prologue) = buffer.new_listener_cursor(50);

        assert_eq!(
            prologue, None,
            "the header is still in the ring and must arrive in band"
        );
        assert_eq!(
            cursor.next_seq, 5,
            "the listener must start at the current run, not inside the previous one"
        );
    }

    #[test]
    fn given_cursor_inside_header_chunks_when_creating_listener_cursor_then_it_skips_them() {
        let mut buffer = FanoutBuffer::new(100, 1024 * 1024);
        for _ in 0..6 {
            buffer.push(bytes("chunk"));
        }
        buffer.install_prologue(bytes("spread-header"), 4, 5);

        let (cursor, prologue) = buffer.new_listener_cursor(1);

        assert_eq!(prologue, Some(bytes("spread-header")));
        assert_eq!(
            cursor.next_seq, 6,
            "the listener starts after the chunks that only carried header fragments"
        );
    }

    #[test]
    fn given_burst_cursor_when_created_then_it_starts_n_chunks_behind_write_head() {
        let mut buffer = FanoutBuffer::new(10, 1024);
        buffer.push(bytes("1"));
        buffer.push(bytes("2"));
        buffer.push(bytes("3"));
        buffer.push(bytes("4"));
        buffer.push(bytes("5"));

        let cursor = buffer.new_cursor_with_burst(2);

        assert_eq!(cursor.next_seq, 3);
    }

    #[test]
    fn given_discontinuity_when_creating_listener_cursor_then_it_starts_at_the_write_head() {
        let mut buffer = FanoutBuffer::new(10, 1024);
        buffer.push(bytes("before-pause"));
        buffer.mark_discontinuity();
        buffer.push(bytes("after-resume"));

        let (cursor, prologue) = buffer.new_listener_cursor(50);

        assert_eq!(prologue, None);
        assert_eq!(
            cursor.next_seq, 1,
            "a new listener must start after the discontinuity, not inside the old audio"
        );
    }

    #[test]
    fn given_connected_cursor_when_marking_discontinuity_then_it_still_reads_prior_audio() {
        let mut buffer = FanoutBuffer::new(10, 1024);
        buffer.push(bytes("1"));
        buffer.push(bytes("2"));
        let mut cursor = ListenerCursor { next_seq: 0 };

        buffer.mark_discontinuity();

        assert_eq!(buffer.read_from_cursor(&mut cursor), Some(bytes("1")));
        assert_eq!(buffer.read_from_cursor(&mut cursor), Some(bytes("2")));
    }

    #[test]
    fn given_cursor_at_write_head_when_reading_then_returns_none() {
        let mut buffer = FanoutBuffer::new(10, 1024);
        buffer.push(bytes("1"));

        let mut cursor = buffer.new_cursor();

        assert_eq!(buffer.read_from_cursor(&mut cursor), None);
    }

    #[test]
    fn given_shared_fanout_buffer_when_push_and_read_concurrently_then_no_corruption_occurs() {
        let shared = FanoutBuffer::new(200, 1024 * 1024).shared();

        let writer_buffer = Arc::clone(&shared);
        let writer = thread::spawn(move || {
            for i in 0..100u64 {
                let mut guard = writer_buffer.write().unwrap();
                guard.push(Bytes::from(format!("chunk-{i}")));
            }
        });

        let reader_buffer = Arc::clone(&shared);
        let reader = thread::spawn(move || {
            let mut cursor = ListenerCursor { next_seq: 0 };
            let mut received = Vec::new();

            // Bounded so a dropped chunk fails the test instead of hanging CI.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while received.len() < 100 {
                assert!(
                    std::time::Instant::now() < deadline,
                    "reader received only {} of 100 chunks within 5s",
                    received.len()
                );

                let chunk = {
                    let guard = reader_buffer.read().unwrap();
                    guard.read_from_cursor(&mut cursor)
                };

                if let Some(data) = chunk {
                    received.push(data);
                } else {
                    thread::yield_now();
                }
            }

            received
        });

        writer.join().unwrap();
        let received = reader.join().unwrap();

        assert_eq!(received.len(), 100);
        assert_eq!(received.first(), Some(&bytes("chunk-0")));
        assert_eq!(received.last(), Some(&bytes("chunk-99")));
    }
}
