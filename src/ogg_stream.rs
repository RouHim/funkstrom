use bytes::Bytes;
use log::warn;

use crate::fanout_buffer::FanoutBuffer;

/// Bytes handed to the ring per chunk. Encoder chunks are read at this size,
/// so pages are split into the same granularity listeners received before.
const OUTPUT_CHUNK_SIZE: usize = 8192;

/// A page that does not fit in this many buffered bytes cannot be a valid Ogg
/// page (the format bound is ~65 KiB); stop rewriting rather than growing
/// without bound if the encoder output is not Ogg.
const MAX_PENDING_BYTES: usize = 128 * 1024;

/// Upper bound for the canonical header pages we keep for late listeners.
/// Real Opus and Vorbis headers are a few hundred bytes; a stream that keeps
/// reporting granule-zero pages past this is not something we can replay.
const MAX_HEADER_BYTES: usize = 64 * 1024;

const OGG_MAGIC: &[u8; 4] = b"OggS";
const PAGE_HEADER_LEN: usize = 27;
const TYPE_OFFSET: usize = 5;
const GRANULE_OFFSET: usize = 6;
const SERIAL_OFFSET: usize = 14;
const SEQUENCE_OFFSET: usize = 18;
const CRC_OFFSET: usize = 22;

const HEADER_TYPE_BOS: u8 = 0x02;
const HEADER_TYPE_EOS: u8 = 0x04;

/// `-1` in the page header: no packet ends on this page, so the position is
/// not a usable time reference.
const GRANULE_UNKNOWN: u64 = u64::MAX;

enum PageScan {
    Incomplete,
    Invalid,
    Complete(usize),
}

/// Turns the per-track Ogg runs of an encoder into one continuous logical
/// stream.
///
/// FFmpeg starts a new Ogg bitstream for every track: a fresh BOS page,
/// OpusHead/OpusTags, a new serial, page sequence zero and granule zero,
/// ending in an EOS page. Players that chain Ogg streams are rare; Android's
/// media stack either stops at the EOS page or hands the new chain's codec
/// headers to the decoder as audio. A radio stream must therefore stay one
/// logical stream for its whole life.
///
/// The first run supplies the canonical header pages and stream serial. Every
/// later run's header pages and EOS/sequence/granule resets are removed, and
/// its audio pages are renumbered and re-timed so the pages continue the same
/// stream. Non-Ogg formats pass through untouched.
#[derive(Debug)]
pub(crate) struct OggStream {
    rewrite: bool,
    /// Bytes of an incomplete page (or the start of the stream).
    pending: Vec<u8>,
    /// The input did not look like Ogg pages; forward it verbatim from now on.
    passthrough: bool,
    canonical_serial: Option<u32>,
    next_page_sequence: u32,
    last_granule: u64,
    /// Canonical header pages collected from the first run, before they are
    /// handed to the ring.
    header: Vec<u8>,
    header_emitted: bool,
    /// Whether the current encoder run continues the canonical stream.
    continuation: bool,
    /// Added to a continuation run's granule positions so they continue the
    /// canonical timeline.
    granule_offset: Option<i128>,
}

impl OggStream {
    pub(crate) fn new(rewrite: bool) -> Self {
        Self {
            rewrite,
            pending: Vec::new(),
            passthrough: false,
            canonical_serial: None,
            next_page_sequence: 0,
            last_granule: 0,
            header: Vec::new(),
            header_emitted: false,
            continuation: false,
            granule_offset: None,
        }
    }

    /// Feeds one encoder chunk, appending the container bytes that belong in
    /// the stream to `buffer`. The canonical header, once complete, is also
    /// installed as the buffer prologue so late listeners can decode it.
    pub(crate) fn push(&mut self, chunk: Bytes, buffer: &mut FanoutBuffer) {
        if !self.rewrite || self.passthrough {
            buffer.push(chunk);
            return;
        }

        // A killed encoder never writes the container trailer, so the bytes
        // still buffered are the tail of a page that will never complete. The
        // next FFmpeg process starts with its own BOS page; appending it to the
        // stale tail would fabricate a page from two runs' bytes and leave the
        // rest of the new run starting mid-page.
        if !self.pending.is_empty()
            && chunk.len() > TYPE_OFFSET
            && &chunk[..OGG_MAGIC.len()] == OGG_MAGIC
            && chunk[TYPE_OFFSET] & HEADER_TYPE_BOS != 0
        {
            self.pending.clear();
        }

        self.pending.extend_from_slice(&chunk);
        let mut offset = 0;
        while !self.passthrough {
            match scan_page(&self.pending[offset..]) {
                PageScan::Incomplete => break,
                PageScan::Invalid => {
                    self.passthrough = true;
                    break;
                }
                PageScan::Complete(len) => {
                    let page = self.pending[offset..offset + len].to_vec();
                    self.process_page(&page, buffer);
                    offset += len;
                }
            }
        }

        if self.passthrough {
            // The encoder output stopped being a page stream. Forward what
            // was buffered so audio never stalls, and do not rewrite again.
            let remainder = Bytes::from(self.pending.split_off(offset));
            self.pending.clear();
            push_chunks(buffer, remainder);
            return;
        }

        self.pending.drain(..offset);
        if self.pending.len() > MAX_PENDING_BYTES {
            warn!(
                "Ogg page did not complete within {} bytes; disabling stream continuity rewriting",
                MAX_PENDING_BYTES
            );
            let remainder = Bytes::from(std::mem::take(&mut self.pending));
            self.passthrough = true;
            push_chunks(buffer, remainder);
        }
    }

    fn process_page(&mut self, page: &[u8], buffer: &mut FanoutBuffer) {
        let page_type = page[TYPE_OFFSET];
        let is_bos = page_type & HEADER_TYPE_BOS != 0;
        let granule = read_u64(page, GRANULE_OFFSET);
        let serial = read_u32(page, SERIAL_OFFSET);
        let sequence = read_u32(page, SEQUENCE_OFFSET);

        if self.canonical_serial.is_none() {
            if !is_bos {
                self.passthrough = true;
                buffer.push(Bytes::copy_from_slice(page));
                return;
            }
            self.canonical_serial = Some(serial);
            self.next_page_sequence = sequence;
            self.header.clear();
        }

        if !self.header_emitted {
            // A run can fail before it produces its first audio page. Its
            // header was never handed out, so the next run can become the
            // canonical one.
            if is_bos && self.canonical_serial != Some(serial) {
                self.canonical_serial = Some(serial);
                self.next_page_sequence = sequence;
                self.header.clear();
            }

            if granule == 0 {
                let header_page = self.rewrite_page(page, false);
                self.header.extend_from_slice(&header_page);
                if self.header.len() > MAX_HEADER_BYTES {
                    warn!(
                        "Ogg header exceeded {} bytes; replaying it without a prologue",
                        MAX_HEADER_BYTES
                    );
                    let header = Bytes::from(std::mem::take(&mut self.header));
                    push_chunks(buffer, header);
                    self.header_emitted = true;
                }
                return;
            }

            self.header_emitted = true;
            if !self.header.is_empty() {
                let header = Bytes::from(std::mem::take(&mut self.header));
                let start_seq = buffer.next_seq;
                push_chunks(buffer, header.clone());
                let end_seq = buffer.next_seq.saturating_sub(1);
                buffer.install_prologue(header, start_seq, end_seq);
            }
            let audio_page = self.rewrite_page(page, false);
            push_chunks(buffer, Bytes::from(audio_page));
            return;
        }

        if is_bos {
            // A new encoder run: its header describes the same codec and is
            // replaced by the canonical header. Drop these pages and continue
            // at the first audio page.
            self.continuation = true;
            self.granule_offset = None;
            return;
        }

        if self.continuation && granule == 0 {
            // OpusTags/Vorbis comment page of the new run.
            return;
        }

        let audio_page = self.rewrite_page(page, self.continuation);
        push_chunks(buffer, Bytes::from(audio_page));
    }

    /// Returns the page with the canonical serial, the next sequence number
    /// and a granule position offset into the canonical timeline. The EOS flag
    /// is cleared: the page belongs to the middle of the stream now. Header
    /// flag changes require a fresh CRC, which is recomputed here.
    fn rewrite_page(&mut self, page: &[u8], continuation: bool) -> Vec<u8> {
        let serial = self
            .canonical_serial
            .unwrap_or_else(|| read_u32(page, SERIAL_OFFSET));
        let mut rewritten = page.to_vec();
        rewritten[TYPE_OFFSET] &= !HEADER_TYPE_EOS;
        rewritten[SERIAL_OFFSET..SERIAL_OFFSET + 4].copy_from_slice(&serial.to_le_bytes());
        rewritten[SEQUENCE_OFFSET..SEQUENCE_OFFSET + 4]
            .copy_from_slice(&self.next_page_sequence.to_le_bytes());
        self.next_page_sequence = self.next_page_sequence.wrapping_add(1);

        let granule = read_u64(page, GRANULE_OFFSET);
        if granule != GRANULE_UNKNOWN {
            let granule = if continuation {
                let offset = match self.granule_offset {
                    Some(offset) => offset,
                    None => {
                        // A fresh encoder run starts its granule timeline at
                        // zero, so the canonical position of its first page is
                        // the end of the previous run plus that page's own
                        // duration. Adding the previous end keeps the page
                        // durations intact; mapping the page itself onto the
                        // previous end would collapse one page of audio.
                        let offset = self.last_granule as i128;
                        self.granule_offset = Some(offset);
                        offset
                    }
                };
                (granule as i128 + offset).clamp(0, u64::MAX as i128) as u64
            } else {
                granule
            };
            rewritten[GRANULE_OFFSET..GRANULE_OFFSET + 8].copy_from_slice(&granule.to_le_bytes());
            self.last_granule = granule;
        }

        rewritten[CRC_OFFSET..CRC_OFFSET + 4].fill(0);
        let crc = ogg_crc(&rewritten);
        rewritten[CRC_OFFSET..CRC_OFFSET + 4].copy_from_slice(&crc.to_le_bytes());
        rewritten
    }
}

fn push_chunks(buffer: &mut FanoutBuffer, data: Bytes) {
    let mut start = 0;
    while start < data.len() {
        let end = (start + OUTPUT_CHUNK_SIZE).min(data.len());
        buffer.push(data.slice(start..end));
        start = end;
    }
}

fn scan_page(buf: &[u8]) -> PageScan {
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
    let header_end = PAGE_HEADER_LEN + segments;
    if buf.len() < header_end {
        return PageScan::Incomplete;
    }
    let body: usize = buf[PAGE_HEADER_LEN..header_end]
        .iter()
        .map(|segment| usize::from(*segment))
        .sum();
    if buf.len() < header_end + body {
        PageScan::Incomplete
    } else {
        PageScan::Complete(header_end + body)
    }
}

fn read_u32(page: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        page[offset],
        page[offset + 1],
        page[offset + 2],
        page[offset + 3],
    ])
}

fn read_u64(page: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        page[offset],
        page[offset + 1],
        page[offset + 2],
        page[offset + 3],
        page[offset + 4],
        page[offset + 5],
        page[offset + 6],
        page[offset + 7],
    ])
}

/// Ogg's CRC: polynomial 0x04C11DB7, initial value zero, no reflection and no
/// final xor, computed over the whole page with the CRC field zeroed.
fn ogg_crc(page: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &byte in page {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04c1_1db7
            } else {
                crc << 1
            };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERIAL_A: u32 = 0x0dec_afbe;
    const SERIAL_B: u32 = 0x1357_9bdf;

    fn page(page_type: u8, granule: u64, serial: u32, sequence: u32, body: &[u8]) -> Vec<u8> {
        let mut lacing = Vec::new();
        let mut remaining = body.len();
        while remaining > 0 {
            let segment = remaining.min(255);
            lacing.push(segment as u8);
            remaining -= segment;
        }

        let mut page = Vec::with_capacity(PAGE_HEADER_LEN + lacing.len() + body.len());
        page.extend_from_slice(OGG_MAGIC);
        page.push(0);
        page.push(page_type);
        page.extend_from_slice(&granule.to_le_bytes());
        page.extend_from_slice(&serial.to_le_bytes());
        page.extend_from_slice(&sequence.to_le_bytes());
        page.extend_from_slice(&0u32.to_le_bytes());
        page.push(lacing.len() as u8);
        page.extend_from_slice(&lacing);
        page.extend_from_slice(body);
        let crc = ogg_crc(&page);
        page[CRC_OFFSET..CRC_OFFSET + 4].copy_from_slice(&crc.to_le_bytes());
        page
    }

    fn header_pages(serial: u32) -> Vec<u8> {
        let mut header = page(HEADER_TYPE_BOS, 0, serial, 0, b"OpusHead");
        header.extend_from_slice(&page(0, 0, serial, 1, b"OpusTags-stream"));
        header
    }

    fn single_run(serial: u32, end_granule: u64) -> Vec<u8> {
        let mut stream = header_pages(serial);
        stream.extend_from_slice(&page(0, 48_000, serial, 2, &[0xfc; 900]));
        stream.extend_from_slice(&page(HEADER_TYPE_EOS, end_granule, serial, 3, &[0xfd; 700]));
        stream
    }

    fn two_runs() -> Vec<u8> {
        let mut stream = single_run(SERIAL_A, 96_000);
        stream.extend_from_slice(&single_run(SERIAL_B, 90_000));
        stream
    }

    fn ring_bytes(buffer: &FanoutBuffer) -> Vec<u8> {
        buffer
            .ring
            .iter()
            .flat_map(|(_, chunk)| chunk.iter().copied())
            .collect()
    }

    fn parse_pages(stream: &[u8]) -> Vec<(u8, u64, u32, u32, Vec<u8>)> {
        let mut pages = Vec::new();
        let mut offset = 0;
        while offset < stream.len() {
            let PageScan::Complete(len) = scan_page(&stream[offset..]) else {
                panic!("incomplete page at offset {offset}");
            };
            let page = &stream[offset..offset + len];
            let segments = usize::from(page[26]);
            let header_end = PAGE_HEADER_LEN + segments;
            let stored = read_u32(page, CRC_OFFSET);
            let mut zeroed = page.to_vec();
            zeroed[CRC_OFFSET..CRC_OFFSET + 4].fill(0);
            assert_eq!(ogg_crc(&zeroed), stored, "page CRC must be valid");
            pages.push((
                page[TYPE_OFFSET],
                read_u64(page, GRANULE_OFFSET),
                read_u32(page, SERIAL_OFFSET),
                read_u32(page, SEQUENCE_OFFSET),
                page[header_end..].to_vec(),
            ));
            offset += len;
        }
        pages
    }

    #[test]
    fn given_ffmpeg_opus_head_page_when_computing_crc_then_matches_stored_value() {
        // First page of a real FFmpeg Opus encoder run; the CRC field starts at
        // byte 22 and holds 0x185a87f6.
        const PAGE: [u8; 47] = [
            0x4f, 0x67, 0x67, 0x53, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0xce, 0xa6, 0x0d, 0xe4, 0x00, 0x00, 0x00, 0x00, 0xf6, 0x87, 0x5a, 0x18, 0x01, 0x13,
            0x4f, 0x70, 0x75, 0x73, 0x48, 0x65, 0x61, 0x64, 0x01, 0x02, 0x38, 0x01, 0x80, 0xbb,
            0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let stored = read_u32(&PAGE, CRC_OFFSET);
        let mut page = PAGE;
        page[CRC_OFFSET..CRC_OFFSET + 4].fill(0);
        assert_eq!(ogg_crc(&page), stored);
    }

    #[test]
    fn given_one_encoder_run_when_pushing_then_header_and_audio_form_one_stream() {
        let mut stream = OggStream::new(true);
        let mut buffer = FanoutBuffer::new(100, 1_000_000);
        stream.push(Bytes::from(single_run(SERIAL_A, 96_000)), &mut buffer);

        let pages = parse_pages(&ring_bytes(&buffer));
        assert_eq!(pages.len(), 4);
        assert_eq!(pages[0].0 & HEADER_TYPE_BOS, HEADER_TYPE_BOS);
        assert_eq!(pages[0].2, SERIAL_A);
        assert!(pages.iter().all(|page| page.0 & HEADER_TYPE_EOS == 0));
        assert_eq!(
            pages.iter().map(|page| page.3).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        assert_eq!(
            pages.iter().map(|page| page.1).collect::<Vec<_>>(),
            vec![0, 0, 48_000, 96_000]
        );

        let (_, prologue) = buffer.new_listener_cursor(1);
        assert_eq!(
            prologue
                .expect("late listeners need the canonical header")
                .as_ref(),
            header_pages(SERIAL_A).as_slice()
        );
    }

    #[test]
    fn given_two_encoder_runs_when_pushing_then_the_stream_stays_one_logical_stream() {
        let mut stream = OggStream::new(true);
        let mut buffer = FanoutBuffer::new(100, 10_000_000);
        stream.push(Bytes::from(two_runs()), &mut buffer);

        let stream_bytes = ring_bytes(&buffer);
        let pages = parse_pages(&stream_bytes);

        assert_eq!(
            pages
                .iter()
                .filter(|page| page.0 & HEADER_TYPE_BOS != 0)
                .count(),
            1,
            "the stream must contain exactly one BOS page"
        );
        assert!(
            pages.iter().all(|page| page.0 & HEADER_TYPE_EOS == 0),
            "no page may end the logical stream on a track change"
        );
        assert!(
            pages.iter().all(|page| page.2 == SERIAL_A),
            "all pages must keep the canonical serial"
        );
        assert_eq!(
            pages.iter().map(|page| page.3).collect::<Vec<_>>(),
            (0..pages.len() as u32).collect::<Vec<_>>()
        );
        assert_eq!(
            pages.iter().map(|page| page.1).collect::<Vec<_>>(),
            vec![0, 0, 48_000, 96_000, 144_000, 186_000]
        );
        assert_eq!(
            pages
                .iter()
                .filter(|page| page.4.as_slice() == b"OpusHead")
                .count(),
            1,
            "the continuation run's codec header must not reach the stream"
        );
        assert_eq!(
            pages
                .iter()
                .filter(|page| page.4.as_slice() == b"OpusTags-stream")
                .count(),
            1,
            "the continuation run's comment header must not reach the stream"
        );

        let (_, prologue) = buffer.new_listener_cursor(1);
        assert_eq!(
            prologue
                .expect("late listeners need the canonical header")
                .as_ref(),
            header_pages(SERIAL_A).as_slice()
        );
    }

    #[test]
    fn given_pages_split_across_chunks_when_pushing_then_no_page_is_lost_or_duplicated() {
        let mut ogg = OggStream::new(true);
        let mut buffer = FanoutBuffer::new(100, 10_000_000);
        for byte in two_runs() {
            ogg.push(Bytes::from(vec![byte]), &mut buffer);
        }
        assert_eq!(parse_pages(&ring_bytes(&buffer)).len(), 6);
    }

    #[test]
    fn given_eos_page_with_audio_when_pushed_then_body_is_preserved() {
        let source_pages = parse_pages(&single_run(SERIAL_A, 96_000));
        let mut ogg = OggStream::new(true);
        let mut buffer = FanoutBuffer::new(100, 1_000_000);
        ogg.push(Bytes::from(single_run(SERIAL_A, 96_000)), &mut buffer);

        let pages = parse_pages(&ring_bytes(&buffer));
        assert_eq!(pages[3].4, source_pages[3].4);
        assert_eq!(pages[3].0 & HEADER_TYPE_EOS, 0);
    }

    #[test]
    fn given_non_ogg_format_when_pushing_then_chunks_pass_through_untouched() {
        let mut ogg = OggStream::new(false);
        let mut buffer = FanoutBuffer::new(100, 1_000_000);
        let chunk = Bytes::from_static(b"\xff\xfb\x90\x00mp3 frames");
        ogg.push(chunk.clone(), &mut buffer);

        assert_eq!(buffer.ring[0].1, chunk);
        assert!(buffer.new_listener_cursor(1).1.is_none());
    }

    #[test]
    fn given_malformed_first_page_when_pushing_then_bytes_are_forwarded() {
        let mut ogg = OggStream::new(true);
        let mut buffer = FanoutBuffer::new(100, 1_000_000);
        let chunk = Bytes::from_static(b"not an ogg page at all");
        ogg.push(chunk.clone(), &mut buffer);

        assert_eq!(ring_bytes(&buffer), chunk);
    }

    #[test]
    fn given_killed_encoder_tail_when_next_run_starts_then_the_stale_page_is_discarded() {
        // Run A: header and one audio page arrive, then the process is killed
        // before the trailer, leaving the body of its last page incomplete.
        let mut stream_a = header_pages(SERIAL_A);
        stream_a.extend_from_slice(&page(0, 48_000, SERIAL_A, 2, &[0xfc; 900]));
        let mut tail = page(0, 96_000, SERIAL_A, 3, &[0xfe; 700]);
        tail.truncate(tail.len() - 300);
        stream_a.extend_from_slice(&tail);

        let mut ogg = OggStream::new(true);
        let mut buffer = FanoutBuffer::new(100, 10_000_000);
        ogg.push(Bytes::from(stream_a), &mut buffer);
        assert!(!ogg.pending.is_empty(), "the tail must stay incomplete");
        ogg.push(Bytes::from(single_run(SERIAL_B, 90_000)), &mut buffer);

        assert!(
            !ogg.passthrough,
            "a new run after a killed encoder must keep being rewritten"
        );

        let stream_bytes = ring_bytes(&buffer);
        let pages = parse_pages(&stream_bytes);
        assert_eq!(
            pages
                .iter()
                .filter(|page| page.0 & HEADER_TYPE_BOS != 0)
                .count(),
            1,
            "the stream must contain exactly one BOS page"
        );
        assert!(
            pages.iter().all(|page| page.0 & HEADER_TYPE_EOS == 0),
            "no page may end the logical stream after a track change"
        );
        assert!(
            pages.iter().all(|page| page.2 == SERIAL_A),
            "all pages must keep the canonical serial"
        );
        assert_eq!(
            pages.iter().map(|page| page.3).collect::<Vec<_>>(),
            (0..pages.len() as u32).collect::<Vec<_>>(),
            "page sequence numbers must stay continuous"
        );
        let granules: Vec<u64> = pages.iter().map(|page| page.1).collect();
        assert_eq!(granules, vec![0, 0, 48_000, 96_000, 138_000]);
        assert_eq!(pages.len(), 5, "no page may be fabricated from stale bytes");
        assert_eq!(pages[2].4, vec![0xfc; 900]);
        assert_eq!(
            pages[3].4,
            vec![0xfc; 900],
            "the new run's audio must arrive whole"
        );
        assert_eq!(pages[4].4, vec![0xfd; 700]);
    }

    #[test]
    fn given_abandoned_first_run_when_pushing_then_the_next_run_becomes_canonical() {
        let mut ogg = OggStream::new(true);
        let mut buffer = FanoutBuffer::new(100, 1_000_000);
        let mut stream = page(HEADER_TYPE_BOS, 0, SERIAL_A, 0, b"OpusHead");
        stream.extend_from_slice(&single_run(SERIAL_B, 60_000));
        ogg.push(Bytes::from(stream), &mut buffer);

        let pages = parse_pages(&ring_bytes(&buffer));
        assert_eq!(pages.iter().filter(|page| page.2 == SERIAL_A).count(), 0);
        assert_eq!(
            pages
                .iter()
                .filter(|page| page.4.as_slice() == b"OpusHead")
                .count(),
            1
        );
        assert!(pages.iter().all(|page| page.2 == SERIAL_B));
    }
}
