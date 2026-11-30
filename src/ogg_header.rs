use bytes::Bytes;

/// Upper bound on the bytes buffered while looking for the end of the header.
/// Real Opus and Vorbis headers are a few hundred bytes; a stream that keeps
/// reporting header pages past this is not something we can replay safely.
const MAX_HEADER_BYTES: usize = 64 * 1024;

const OGG_MAGIC: &[u8; 4] = b"OggS";
const PAGE_HEADER_LEN: usize = 27;
const HEADER_TYPE_BOS: u8 = 0x02;

/// What feeding a chunk did to the header capture.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CaptureStep {
    /// Not the start of a logical stream and nothing was being captured.
    Idle,
    /// A new logical stream began and its header is not complete yet. Any
    /// header kept for the previous run is now stale.
    Started,
    /// Header pages are accumulating; the first audio page has not appeared.
    Pending,
    /// The header pages of the logical stream that started at `start_seq` are
    /// complete. A player needs exactly these bytes before the pages that
    /// follow.
    Complete { header: Bytes, start_seq: u64 },
}

enum PageScan {
    Incomplete,
    Invalid,
    Complete(usize),
}

/// Length of the complete page at the start of `buf`, if it is fully present.
fn page_len(buf: &[u8]) -> PageScan {
    if buf.len() < OGG_MAGIC.len() {
        return if OGG_MAGIC.starts_with(buf) {
            PageScan::Incomplete
        } else {
            PageScan::Invalid
        };
    }
    if &buf[..OGG_MAGIC.len()] != OGG_MAGIC {
        return PageScan::Invalid;
    }
    if buf.len() < PAGE_HEADER_LEN {
        return PageScan::Incomplete;
    }
    let segments = usize::from(buf[26]);
    if buf.len() < PAGE_HEADER_LEN + segments {
        return PageScan::Incomplete;
    }
    let body: usize = buf[27..27 + segments].iter().map(|s| usize::from(*s)).sum();
    if buf.len() < PAGE_HEADER_LEN + segments + body {
        return PageScan::Incomplete;
    }
    PageScan::Complete(PAGE_HEADER_LEN + segments + body)
}

fn granule_position(page: &[u8]) -> u64 {
    u64::from_le_bytes([
        page[6], page[7], page[8], page[9], page[10], page[11], page[12], page[13],
    ])
}

/// Collects the container header pages at the start of an encoder run.
///
/// Ogg streams begin with pages that describe the codec (OpusHead/OpusTags,
/// Vorbis identification/comment/setup). FFmpeg writes them once per run, at
/// byte 0 of its output, before any audio page. They are needed by every
/// player that joins later, so they must be kept around after they scroll out
/// of the audio ring.
#[derive(Debug, Default)]
pub(crate) struct HeaderCapture {
    pending: Vec<u8>,
    active: bool,
    start_seq: u64,
}

impl HeaderCapture {
    /// Feeds one chunk read from the encoder. `chunk_seq` names the ring slot
    /// the chunk is about to occupy.
    pub(crate) fn push(&mut self, chunk: &[u8], chunk_seq: u64) -> CaptureStep {
        let started = !self.active;
        if self.active {
            self.pending.extend_from_slice(chunk);
        } else {
            if !starts_logical_stream(chunk) {
                return CaptureStep::Idle;
            }
            self.pending.clear();
            self.pending.extend_from_slice(chunk);
            self.active = true;
            self.start_seq = chunk_seq;
        }

        let mut offset = 0;
        let mut first_page = true;
        loop {
            let available = &self.pending[offset..];
            if available.len() < OGG_MAGIC.len() {
                if !OGG_MAGIC.starts_with(available) {
                    return self.abandon();
                }
                return self.hold(started);
            }
            if &available[..OGG_MAGIC.len()] != OGG_MAGIC {
                return self.abandon();
            }
            if available.len() < PAGE_HEADER_LEN {
                return self.hold(started);
            }
            if first_page && available[5] & HEADER_TYPE_BOS == 0 {
                return self.abandon();
            }
            first_page = false;
            // Header pages carry granule position 0; the first audio page
            // carries the position of its last completed packet (or -1 when a
            // packet continues on the next page). The position is in the fixed
            // page header, so the page body itself never needs buffering.
            if granule_position(available) != 0 {
                let header = Bytes::copy_from_slice(&self.pending[..offset]);
                self.active = false;
                self.pending.clear();
                return CaptureStep::Complete {
                    header,
                    start_seq: self.start_seq,
                };
            }
            match page_len(available) {
                PageScan::Incomplete => return self.hold(started),
                PageScan::Invalid => return self.abandon(),
                PageScan::Complete(len) => offset += len,
            }
            if offset > MAX_HEADER_BYTES {
                return self.abandon();
            }
        }
    }

    fn hold(&mut self, started: bool) -> CaptureStep {
        if self.pending.len() > MAX_HEADER_BYTES {
            return self.abandon();
        }
        if started {
            CaptureStep::Started
        } else {
            CaptureStep::Pending
        }
    }

    fn abandon(&mut self) -> CaptureStep {
        self.active = false;
        self.pending.clear();
        CaptureStep::Idle
    }
}

/// Whether this chunk begins a new Ogg logical stream. The encoder writes the
/// BOS page as the first bytes of every run, so the flag can only be set at
/// offset 0; mid-run chunks never carry it.
fn starts_logical_stream(chunk: &[u8]) -> bool {
    if chunk.len() < OGG_MAGIC.len() {
        return OGG_MAGIC.starts_with(chunk);
    }
    if &chunk[..OGG_MAGIC.len()] != OGG_MAGIC {
        return false;
    }
    match chunk.get(5) {
        Some(header_type) => header_type & HEADER_TYPE_BOS != 0,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two Opus header pages followed by an audio page, as FFmpeg emits them.
    fn opus_stream() -> Vec<u8> {
        let mut stream = Vec::new();
        stream.extend_from_slice(&page(HEADER_TYPE_BOS, 0, &[1u8; 19]));
        stream.extend_from_slice(&page(0, 0, &[2u8; 124]));
        stream.extend_from_slice(&page(0, 47_040, &[3u8; 255]));
        stream.extend_from_slice(&page(0, 95_040, &[4u8; 255]));
        stream
    }

    fn page(header_type: u8, granule: u64, body: &[u8]) -> Vec<u8> {
        let mut segments = Vec::new();
        let mut remaining = body.len();
        while remaining > 0 {
            let segment = remaining.min(255);
            segments.push(segment as u8);
            remaining -= segment;
        }
        let mut page = Vec::new();
        page.extend_from_slice(OGG_MAGIC);
        page.push(0);
        page.push(header_type);
        page.extend_from_slice(&granule.to_le_bytes());
        page.extend_from_slice(&7u32.to_le_bytes());
        page.extend_from_slice(&0u32.to_le_bytes());
        page.extend_from_slice(&0u32.to_le_bytes());
        page.push(segments.len() as u8);
        page.extend_from_slice(&segments);
        page.extend_from_slice(body);
        page
    }

    fn header_len() -> usize {
        page(HEADER_TYPE_BOS, 0, &[1u8; 19]).len() + page(0, 0, &[2u8; 124]).len()
    }

    #[test]
    fn given_header_and_audio_in_one_chunk_when_pushing_then_only_header_is_captured() {
        let stream = opus_stream();
        let mut capture = HeaderCapture::default();

        let step = capture.push(&stream, 3);

        assert_eq!(
            step,
            CaptureStep::Complete {
                header: Bytes::copy_from_slice(&stream[..header_len()]),
                start_seq: 3,
            }
        );
    }

    #[test]
    fn given_header_split_across_chunks_when_pushing_then_started_then_complete() {
        let stream = opus_stream();
        let split = page(HEADER_TYPE_BOS, 0, &[1u8; 19]).len() + 10;
        let mut capture = HeaderCapture::default();

        assert_eq!(capture.push(&stream[..split], 4), CaptureStep::Started);
        assert_eq!(
            capture.push(&stream[split..], 5),
            CaptureStep::Complete {
                header: Bytes::copy_from_slice(&stream[..header_len()]),
                start_seq: 4,
            }
        );
    }

    #[test]
    fn given_non_ogg_chunk_when_pushing_then_nothing_is_captured() {
        let mut capture = HeaderCapture::default();

        assert_eq!(
            capture.push(b"\xff\xfb\x90\x00mp3 frames", 0),
            CaptureStep::Idle
        );
    }

    #[test]
    fn given_ogg_page_without_bos_flag_when_pushing_then_it_is_rejected() {
        let mut capture = HeaderCapture::default();
        let audio_page = page(0, 47_040, &[3u8; 32]);

        assert_eq!(capture.push(&audio_page, 9), CaptureStep::Idle);
    }

    #[test]
    fn given_malformed_page_while_capturing_then_capture_is_abandoned() {
        let mut capture = HeaderCapture::default();
        let mut bad = page(HEADER_TYPE_BOS, 0, &[1u8; 8]);
        bad[0] = b'X';

        assert_eq!(capture.push(&bad, 0), CaptureStep::Idle);
    }

    #[test]
    fn given_completed_capture_when_pushing_audio_then_it_stays_idle() {
        let stream = opus_stream();
        let mut capture = HeaderCapture::default();
        assert!(matches!(
            capture.push(&stream, 0),
            CaptureStep::Complete { .. }
        ));

        assert_eq!(
            capture.push(&page(0, 142_080, &[5u8; 64]), 1),
            CaptureStep::Idle
        );
    }
}
