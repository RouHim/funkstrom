use bytes::Bytes;
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct StatusResponse {
    pub(crate) station_name: String,
    pub(crate) station_description: String,
    pub(crate) station_genre: String,
    pub(crate) streams: Vec<StreamStatus>,
    pub(crate) uptime: String,
    pub(crate) version: String,
}

#[derive(Serialize)]
pub(crate) struct StreamStatus {
    pub(crate) name: String,
    pub(crate) bitrate: u32,
    pub(crate) status: String,
    pub(crate) buffer_chunks: usize,
    pub(crate) buffer_bytes: usize,
    pub(crate) listeners: usize,
}

// Template context structures
pub(crate) struct InfoPageContext {
    pub(crate) station_name: String,
    pub(crate) track_title: String,
    pub(crate) track_artist: String,
    pub(crate) album: String,
    pub(crate) station_description: String,
    pub(crate) station_genre: String,
    pub(crate) bitrate: u32,
    pub(crate) public_url: String,
    pub(crate) streams: Vec<StreamLink>,
    pub(crate) first_stream: String,
    pub(crate) first_mime: String,
    pub(crate) version: String,
    pub(crate) listeners: usize,
    pub(crate) uptime: String,
    /// `/cover.jpg` when the current track carries artwork, otherwise a 1x1
    /// transparent pixel, so the page never requests an image that does not exist.
    pub(crate) cover_src: String,
}

pub(crate) struct StreamLink {
    pub(crate) name: String,
    pub(crate) bitrate: u32,
    pub(crate) url: String,
    pub(crate) mime: String,
    pub(crate) format: String,
    pub(crate) listeners: usize,
    pub(crate) is_active: bool,
}

/// Extract cover art from an audio file's embedded tags.
/// Returns (image_bytes, mime_type) if the file has embedded cover art.
pub(crate) fn extract_cover_from_file(path: &std::path::Path) -> Option<(Vec<u8>, String)> {
    let tag = audiotags::Tag::new().read_from_path(path).ok()?;
    // `Tag::album()` builds an `Album` from the album *title*, so it is None for
    // any file without a TALB tag even when the picture is present.
    let cover = tag.album_cover()?;
    let mime: &'static str = cover.mime_type.into();
    Some((cover.data.to_vec(), mime.to_string()))
}
/// Strip the characters that delimit ICY metadata fields.
///
/// A title containing `'` or `;` could otherwise forge additional fields for the
/// player, so both are neutralised before the block is built. They are replaced
/// one-for-one with a space, keeping the byte length (and block count) stable.
fn sanitize_icy_field(value: &str) -> String {
    value
        .chars()
        .map(|ch| match ch {
            '\'' | ';' | '\r' | '\n' => ' ',
            other => other,
        })
        .collect()
}

fn build_icy_metadata_block(artist_title: &str, stream_url: Option<&str>) -> Vec<u8> {
    let stream_url = stream_url.unwrap_or("");
    let stream_title = format!(
        "StreamTitle='{}';StreamUrl='{}';",
        sanitize_icy_field(artist_title),
        sanitize_icy_field(stream_url)
    );
    let len = stream_title.len();
    let blocks = len.div_ceil(16).min(255) as u8;
    let padded_len = blocks as usize * 16;
    // The cap can land inside a multi-byte character; players would decode the
    // block as invalid text, so step back to a character boundary.
    let mut copy_len = len.min(padded_len);
    while !stream_title.is_char_boundary(copy_len) {
        copy_len -= 1;
    }
    let mut block = vec![0u8; 1 + padded_len];
    block[0] = blocks;
    block[1..1 + copy_len].copy_from_slice(&stream_title.as_bytes()[..copy_len]);
    block
}

/// Interval between ICY metadata blocks, advertised as `icy-metaint`.
pub(crate) const METADATA_INTERVAL: usize = 16000;

/// One listener's ICY framing: splits that listener's audio at `metaint`
/// boundaries and inserts a metadata block at each one.
///
/// Per connection, because the byte offset and the last announced track are
/// properties of the connection, not of the stream. The interval and the
/// artwork URL are fixed for its lifetime.
pub(crate) struct IcyWriter {
    metaint: usize,
    stream_url: Option<String>,
    bytes_since_meta: usize,
    last_meta_str: String,
}

impl IcyWriter {
    pub(crate) fn new(metaint: usize, stream_url: Option<String>) -> Self {
        Self {
            metaint,
            stream_url,
            bytes_since_meta: 0,
            last_meta_str: String::new(),
        }
    }

    /// Splits `chunk` at metadata boundaries and returns the blocks to send, in
    /// order: audio, metadata, audio, ...
    ///
    /// Byte counters start at 0 from the first audio byte, so no metadata block
    /// leads the stream (VLC and GStreamer's icydemux count from the HTTP body
    /// start; a leading block would be read as audio and misalign every
    /// boundary after it).
    pub(crate) fn push(&mut self, chunk: Bytes, current_meta_str: &str) -> Vec<Bytes> {
        let mut output = Vec::new();
        let mut offset = 0;
        while offset < chunk.len() {
            let remaining_in_interval = self.metaint.saturating_sub(self.bytes_since_meta);
            let consume = remaining_in_interval.min(chunk.len() - offset);

            if consume > 0 {
                output.push(chunk.slice(offset..offset + consume));
                offset += consume;
                self.bytes_since_meta += consume;
            }

            if self.bytes_since_meta >= self.metaint {
                let block: Vec<u8> = if current_meta_str != self.last_meta_str {
                    self.last_meta_str = current_meta_str.to_string();
                    build_icy_metadata_block(&self.last_meta_str, self.stream_url.as_deref())
                } else {
                    vec![0x00]
                };
                output.push(Bytes::from(block));
                self.bytes_since_meta = 0;
            }
        }
        output
    }
}

/// Escape a value for HTML text and quoted-attribute contexts.
///
/// Track tags and third-party API responses reach the page as plain strings.
/// Without escaping, a title carrying markup is stored cross-site scripting on
/// the public station page.
fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

/// Render the info page HTML by substituting placeholders in the template via string replacement.
///
/// Every interpolated value is HTML-escaped (see [`escape_html`]).
pub(crate) fn render_info_page(ctx: &InfoPageContext, template: &str) -> String {
    let mut html = template.to_owned();

    // Process {% for stream in streams %}...{% endfor %} blocks
    while let Some(start) = html.find("{% for stream in streams %}") {
        let body_start = start + "{% for stream in streams %}".len();
        let end = html[body_start..]
            .find("{% endfor %}")
            .map(|p| body_start + p)
            .expect("missing {% endfor %} in template");
        let inner = html[body_start..end].to_owned();

        let mut replacement = String::new();
        for stream in &ctx.streams {
            let active_class = if stream.is_active { " active" } else { "" };
            let aria_pressed = if stream.is_active { "true" } else { "false" };
            replacement.push_str(
                &inner
                    .replace("{{ stream.name }}", &escape_html(&stream.name))
                    .replace("{{ stream.bitrate }}", &stream.bitrate.to_string())
                    .replace("{{ stream.url }}", &escape_html(&stream.url))
                    .replace("{{ stream.mime }}", &escape_html(&stream.mime))
                    .replace("{{ stream.format }}", &escape_html(&stream.format))
                    .replace("{{ stream.listeners }}", &stream.listeners.to_string())
                    .replace("{{ stream.active_class }}", active_class)
                    .replace("{{ stream.aria_pressed }}", aria_pressed),
            );
        }

        let endfor_end = end + "{% endfor %}".len();
        html.replace_range(start..endfor_end, &replacement);
    }

    html.replace("{{ station_name }}", &escape_html(&ctx.station_name))
        .replace("{{ first_stream }}", &escape_html(&ctx.first_stream))
        .replace("{{ first_mime }}", &escape_html(&ctx.first_mime))
        .replace("{{ station_genre }}", &escape_html(&ctx.station_genre))
        .replace(
            "{{ station_description }}",
            &escape_html(&ctx.station_description),
        )
        .replace("{{ track_title }}", &escape_html(&ctx.track_title))
        .replace("{{ track_artist }}", &escape_html(&ctx.track_artist))
        .replace("{{ album }}", &escape_html(&ctx.album))
        .replace("{{ bitrate }}", &ctx.bitrate.to_string())
        .replace("{{ public_url }}", &escape_html(&ctx.public_url))
        .replace("{{ version }}", &escape_html(&ctx.version))
        .replace("{{ listeners }}", &ctx.listeners.to_string())
        .replace("{{ uptime }}", &escape_html(&ctx.uptime))
        .replace("{{ cover_src }}", &escape_html(&ctx.cover_src))
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- build_icy_metadata_block tests ---

    #[test]
    fn given_short_title_when_building_metadata_block_then_pads_to_16_bytes() {
        // "Artist - Title" = 15 chars
        // "StreamTitle='Artist - Title';StreamUrl='';" = 13 + 15 + 18 = 46 chars
        // N = ceil(46 / 16) = 3, padded = 48 bytes
        let block = build_icy_metadata_block("Artist - Title", None);
        assert_eq!(block.len(), 1 + 3 * 16); // 49 bytes
        assert_eq!(block[0], 3); // 3 blocks
        let expected_prefix = b"StreamTitle='Artist - Title';StreamUrl='';";
        assert_eq!(&block[1..1 + expected_prefix.len()], expected_prefix);
        // Remaining bytes should be null padding
        assert!(block[1 + expected_prefix.len()..].iter().all(|&b| b == 0));
    }

    #[test]
    fn given_exact_16_boundary_when_building_metadata_block_then_correct_block_count() {
        // 31-byte payload → ceil(31/16) = 2 blocks
        let block = build_icy_metadata_block("AB", None);
        assert_eq!(block[0], 2);
        assert_eq!(block.len(), 1 + 2 * 16);
    }

    #[test]
    fn given_empty_title_when_building_metadata_block_then_still_valid() {
        let block = build_icy_metadata_block("", None);
        assert_eq!(block[0], 2); // "StreamTitle='';StreamUrl='';" = 30 chars → ceil(30/16)=2
        assert!(block[1..].iter().any(|&b| b != 0)); // has content
    }

    #[test]
    fn given_very_long_title_when_building_metadata_block_then_clamped_to_255_blocks() {
        let long = "X".repeat(5000);
        let block = build_icy_metadata_block(&long, None);
        assert_eq!(block[0], 255); // clamped
        assert_eq!(block.len(), 1 + 255 * 16); // 4081 bytes
    }

    #[test]
    fn given_multibyte_title_past_the_cap_when_building_then_payload_stays_valid_utf8() {
        // Two-byte characters, so the 4080-byte cap lands inside one of them.
        let long = "ä".repeat(3000);
        let block = build_icy_metadata_block(&long, None);

        let payload = &block[1..];
        let text_end = payload
            .iter()
            .rposition(|byte| *byte != 0)
            .map(|index| index + 1)
            .unwrap_or(0);
        assert!(
            std::str::from_utf8(&payload[..text_end]).is_ok(),
            "metadata text must not be cut mid-character"
        );
    }

    #[test]
    fn given_special_characters_when_building_metadata_block_then_utf8_preserved() {
        let block = build_icy_metadata_block("Motörhead - Åce of Spädes", None);
        let content = String::from_utf8_lossy(&block[1..]);
        assert!(content.contains("Motörhead"));
        assert!(content.contains("Åce of Spädes"));
    }

    #[test]
    fn given_stream_url_when_building_metadata_block_then_url_included() {
        let block =
            build_icy_metadata_block("Artist - Title", Some("http://example.com/cover.jpg"));
        let content = String::from_utf8_lossy(&block[1..]);
        assert!(content.contains("StreamTitle='Artist - Title';"));
        assert!(content.contains("StreamUrl='http://example.com/cover.jpg';"));
    }

    // --- IcyWriter tests ---

    #[test]
    fn given_bytes_since_meta_zero_when_short_chunk_then_all_output_is_audio() {
        // Regression: no metadata block must appear at byte 0 of the stream.
        let chunk = Bytes::from(vec![0xAA; 100]);
        let mut writer = IcyWriter::new(16000, None);

        let blocks = writer.push(chunk, "Some Artist - Some Track");

        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].len(), 100);
        assert_eq!(writer.bytes_since_meta, 100);
        assert_eq!(writer.last_meta_str, ""); // unchanged — no boundary hit
    }

    #[test]
    fn given_bytes_near_metaint_when_chunk_crosses_boundary_then_metadata_injected() {
        // bytes_since_meta at 15900, chunk of 200 bytes.
        // Should produce: 100 bytes audio, metadata block, 100 bytes audio.
        let chunk = Bytes::from(vec![0xBB; 200]);
        let mut writer = IcyWriter::new(16000, None);
        writer.bytes_since_meta = 15900;

        let blocks = writer.push(chunk, "Artist - Title");

        assert_eq!(blocks.len(), 3, "audio, metadata, audio");
        assert_eq!(blocks[0].len(), 100);
        assert!(
            blocks[1].len() > 1,
            "metadata block must be more than empty \x00"
        );
        assert_eq!(blocks[2].len(), 100);
        assert_eq!(writer.bytes_since_meta, 100);
        assert_eq!(writer.last_meta_str, "Artist - Title");
    }

    #[test]
    fn given_metadata_unchanged_when_boundary_hit_then_empty_block() {
        let chunk = Bytes::from(vec![0xCC; 16000]);
        let mut writer = IcyWriter::new(16000, None);
        writer.bytes_since_meta = 15900;
        writer.last_meta_str = String::from("Artist - Title");

        let blocks = writer.push(chunk, "Artist - Title");

        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[1].len(), 1);
        assert_eq!(blocks[1][0], 0x00);
        assert_eq!(writer.last_meta_str, "Artist - Title");
    }

    #[test]
    fn given_metadata_changed_when_boundary_hit_then_full_block_and_counter_update() {
        let chunk = Bytes::from(vec![0xDD; 16000]);
        let mut writer = IcyWriter::new(16000, None);
        writer.bytes_since_meta = 15900;
        writer.last_meta_str = String::from("Old Artist - Old Title");

        let blocks = writer.push(chunk, "New Artist - New Title");

        assert_eq!(blocks.len(), 3);
        assert!(blocks[1].len() > 1);
        assert_eq!(writer.last_meta_str, "New Artist - New Title");
    }

    #[test]
    fn given_chunk_spanning_multiple_boundaries_then_metadata_at_each() {
        // 50000 bytes, metaint=16000 → boundaries at 16000, 32000, 48000
        let chunk = Bytes::from(vec![0xEE; 50000]);
        let mut writer = IcyWriter::new(16000, None);
        writer.last_meta_str = String::from("Track A - Song A");

        let blocks = writer.push(chunk, "Track A - Song A");

        // Layout: A=[16000] M=[empty] A=[16000] M=[empty] A=[16000] M=[empty] A=[2000]
        assert_eq!(blocks.len(), 7);
        assert_eq!(blocks[0].len(), 16000);
        assert_eq!(blocks[1].len(), 1);
        assert_eq!(blocks[1][0], 0x00);
        assert_eq!(blocks[2].len(), 16000);
        assert_eq!(blocks[3].len(), 1);
        assert_eq!(blocks[4].len(), 16000);
        assert_eq!(blocks[5].len(), 1);
        assert_eq!(blocks[6].len(), 2000);
        assert_eq!(writer.bytes_since_meta, 2000);
        assert_eq!(writer.last_meta_str, "Track A - Song A");
    }

    #[test]
    fn given_chunk_exactly_at_metaint_boundary_then_only_metadata_emitted() {
        let chunk = Bytes::from(vec![0xFF; 100]);
        let mut writer = IcyWriter::new(16000, None);
        writer.bytes_since_meta = 16000;

        let blocks = writer.push(chunk, "Artist - Track");

        assert_eq!(blocks.len(), 2);
        assert!(blocks[0].len() > 1, "first block is metadata");
        assert_eq!(blocks[1].len(), 100, "second block is audio");
        assert_eq!(writer.bytes_since_meta, 100);
    }

    #[test]
    fn given_empty_chunk_when_pushing_then_no_output() {
        let mut writer = IcyWriter::new(16000, None);

        let blocks = writer.push(Bytes::new(), "Artist - Track");

        assert!(blocks.is_empty());
        assert_eq!(writer.bytes_since_meta, 0);
        assert_eq!(writer.last_meta_str, "");
    }

    #[test]
    fn given_counter_past_metaint_when_pushing_then_metadata_emitted_without_underflow() {
        // The writer must survive a counter that already passed the boundary
        // rather than subtracting past zero.
        let mut writer = IcyWriter::new(16000, None);
        writer.bytes_since_meta = 20000;

        let blocks = writer.push(Bytes::from(vec![0x11; 10]), "Artist - Track");

        assert_eq!(blocks.len(), 2, "metadata first, then the audio");
        assert!(blocks[0].len() > 1);
        assert_eq!(blocks[1].len(), 10);
        assert_eq!(writer.bytes_since_meta, 10);
    }

    #[test]
    fn given_stream_url_when_pushing_then_metadata_block_contains_stream_url() {
        let chunk = Bytes::from(vec![0u8; 32000]); // spans two 16000 boundaries
        let mut writer = IcyWriter::new(16000, Some("http://example.com/cover.jpg".to_string()));

        let blocks = writer.push(chunk, "Artist - Title");

        let meta_block = blocks
            .iter()
            .find(|b| b.len() > 1 && b[0] > 0)
            .expect("expected a metadata block");
        let content = String::from_utf8_lossy(&meta_block[1..]);
        assert!(
            content.contains("StreamUrl='http://example.com/cover.jpg'"),
            "expected StreamUrl in metadata, got: {}",
            content
        );
    }

    // --- extract_cover_from_file tests ---

    #[test]
    fn given_file_without_cover_when_extracting_cover_then_returns_none() {
        use std::io::Write;
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        // Write minimal valid MP3 without ID3 tags (or with empty tags)
        // audiotags will fail to find tags, so album() returns None
        tmp.write_all(b"\xFF\xFB\x90\x00").unwrap();
        let result = extract_cover_from_file(tmp.path());
        assert!(result.is_none());
    }

    #[test]
    fn given_file_with_cover_when_extracting_cover_then_returns_image() {
        // Minimal 1x1 white JPEG
        let jpeg_data: &[u8] = &[
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00,
            0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x08, 0x06, 0x06,
            0x07, 0x06, 0x05, 0x08, 0x07, 0x07, 0x07, 0x09, 0x09, 0x08, 0x0A, 0x0C, 0x14, 0x0D,
            0x0C, 0x0B, 0x0B, 0x0C, 0x19, 0x12, 0x13, 0x0F, 0x14, 0x1D, 0x1A, 0x1F, 0x1E, 0x1D,
            0x1A, 0x1C, 0x1C, 0x20, 0x24, 0x2E, 0x27, 0x20, 0x22, 0x2C, 0x23, 0x1C, 0x1C, 0x28,
            0x37, 0x29, 0x2C, 0x30, 0x31, 0x34, 0x34, 0x34, 0x1F, 0x27, 0x39, 0x3D, 0x38, 0x32,
            0x3C, 0x2E, 0x33, 0x34, 0x32, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01,
            0x01, 0x01, 0x11, 0x00, 0xFF, 0xC4, 0x00, 0x1F, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01,
            0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02,
            0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x10,
            0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05, 0x04, 0x04, 0x00, 0x00,
            0x01, 0x7D, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06,
            0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08, 0x23, 0x42,
            0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16,
            0x17, 0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37,
            0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55,
            0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73,
            0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
            0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5,
            0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA,
            0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6,
            0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA,
            0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFF, 0xDA, 0x00, 0x0C,
            0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xD9,
        ];

        // Build a valid MP3 file with an ID3v2 tag containing cover art,
        // using the `id3` crate (already a transitive dependency via audiotags).
        use id3::frame::{Content, Picture, PictureType};
        use id3::{Frame, TagLike};

        let mut tag = id3::Tag::new();
        let picture = Picture {
            mime_type: "image/jpeg".to_string(),
            picture_type: PictureType::CoverFront,
            description: "cover".to_string(),
            data: jpeg_data.to_vec(),
        };
        tag.add_frame(Frame::with_content("APIC", Content::Picture(picture)));
        // No TALB frame: cover art must not depend on the album title existing.

        let mut mp3_bytes = Vec::new();
        tag.write_to(&mut mp3_bytes, id3::Version::Id3v23)
            .expect("failed to write ID3 tag");
        mp3_bytes.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
        mp3_bytes.resize(mp3_bytes.len() + 100, 0x00);
        // audiotags detects format by file extension, so use .mp3
        let tmpdir = tempfile::tempdir().unwrap();
        let audio_path = tmpdir.path().join("test.mp3");
        std::fs::write(&audio_path, &mp3_bytes).unwrap();

        let result = extract_cover_from_file(&audio_path);
        assert!(result.is_some(), "expected cover art to be extracted");
        let (_data, mime_type) = result.unwrap();
        assert_eq!(mime_type, "image/jpeg");
    }

    // --- render_info_page tests ---

    #[cfg(test)]
    fn info_page_context_with_streams(streams: Vec<StreamLink>) -> InfoPageContext {
        InfoPageContext {
            station_name: "Funkstrom FM".to_string(),
            track_title: "Track".to_string(),
            track_artist: "Artist".to_string(),
            album: "The Album".to_string(),
            station_description: "A radio station".to_string(),
            station_genre: "Electronic".to_string(),
            bitrate: 320,
            public_url: "https://radio.example.com".to_string(),
            streams,
            first_stream: "/stream".to_string(),
            first_mime: "audio/mpeg".to_string(),
            version: "1.2.3".to_string(),
            listeners: 42,
            uptime: "01:02:03".to_string(),
            cover_src: "/cover.jpg".to_string(),
        }
    }

    #[cfg(test)]
    fn stream_link(name: &str, bitrate: u32, url: &str) -> StreamLink {
        StreamLink {
            name: name.to_string(),
            bitrate,
            url: url.to_string(),
            mime: "audio/mpeg".to_string(),
            format: "mp3".to_string(),
            listeners: 0,
            is_active: false,
        }
    }

    #[test]
    fn given_template_with_loop_when_two_streams_then_body_repeated_per_stream() {
        let ctx = info_page_context_with_streams(vec![
            stream_link("lo", 128, "/low"),
            stream_link("hi", 320, "/high"),
        ]);
        let template = "A{% for stream in streams %}({{ stream.name }}|{{ stream.bitrate }}|{{ stream.url }}){% endfor %}B";

        let rendered = render_info_page(&ctx, template);

        assert_eq!(rendered, "A(lo|128|/low)(hi|320|/high)B");
    }

    #[test]
    fn given_template_with_loop_when_no_streams_then_loop_block_removed_entirely() {
        let ctx = info_page_context_with_streams(Vec::new());
        let template = "A{% for stream in streams %}({{ stream.name }}){% endfor %}B";

        let rendered = render_info_page(&ctx, template);

        assert_eq!(rendered, "AB");
    }

    #[test]
    fn given_stream_placeholders_in_loop_when_single_stream_then_all_substituted() {
        let ctx = info_page_context_with_streams(vec![stream_link(
            "main",
            256,
            "https://radio.example.com/main",
        )]);
        let template =
            "{% for stream in streams %}<a href=\"{{ stream.url }}\">{{ stream.name }} {{ stream.bitrate }}</a>{% endfor %}";

        let rendered = render_info_page(&ctx, template);

        assert_eq!(
            rendered,
            "<a href=\"https://radio.example.com/main\">main 256</a>"
        );
    }

    #[test]
    fn given_stream_mime_and_active_flag_when_rendering_then_state_expressed_as_class_and_aria() {
        let mut active = stream_link("hi", 320, "/high");
        active.mime = "audio/ogg".to_string();
        active.format = "ogg".to_string();
        active.listeners = 7;
        active.is_active = true;
        let ctx = info_page_context_with_streams(vec![stream_link("lo", 128, "/low"), active]);
        let template = "{% for stream in streams %}[{{ stream.mime }}|{{ stream.format }}|{{ stream.listeners }}|{{ stream.active_class }}|{{ stream.aria_pressed }}]{% endfor %}";

        let rendered = render_info_page(&ctx, template);

        assert_eq!(
            rendered,
            "[audio/mpeg|mp3|0||false][audio/ogg|ogg|7| active|true]"
        );
    }

    #[test]
    fn given_real_template_when_rendered_then_nothing_unsubstituted_survives() {
        let mut active = stream_link("high", 320, "https://radio.example.com/high");
        active.is_active = true;
        let ctx = info_page_context_with_streams(vec![
            active,
            stream_link("stream", 128, "https://radio.example.com/stream"),
        ]);

        let rendered = render_info_page(&ctx, include_str!("../templates/info.html"));

        // A typo in the template ships a literal placeholder to every listener;
        // this is the only check that reads the page the binary actually serves.
        if let Some(start) = rendered.find("{{") {
            let leaked: String = rendered[start..].chars().take(24).collect();
            panic!("unsubstituted placeholder in the served page: {leaked}");
        }
        assert!(
            !rendered.contains("{%"),
            "unhandled template directive left in the served page"
        );

        // One band row per stream, and the two strings e2e/test.sh greps for.
        assert_eq!(rendered.matches("data-stream-name=").count(), 2);
        assert!(rendered.contains("Funkstrom"));
        assert!(rendered.contains("Now Playing"));
    }

    #[test]
    fn given_markup_in_track_metadata_when_rendering_then_every_value_is_html_escaped() {
        let mut ctx = info_page_context_with_streams(vec![stream_link(
            "main",
            128,
            "/stream\"><script>alert(1)</script>",
        )]);
        // Track metadata reaches the page from ID3 tags and from the hearthis.at API.
        ctx.track_title = "<img src=x onerror=alert('title')>".to_string();
        ctx.track_artist = "</script><script>alert(1)</script>".to_string();
        ctx.album = "Tom & Jerry's \"Best\"".to_string();
        ctx.station_description = "<b>not bold</b>".to_string();

        let rendered = render_info_page(&ctx, include_str!("../templates/info.html"));

        assert!(
            !rendered.contains("<script>alert(1)</script>"),
            "track metadata must never reach the page as live markup"
        );
        assert!(!rendered.contains("<img src=x"));
        assert!(!rendered.contains("<b>not bold</b>"));
        assert!(rendered.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(rendered.contains("Tom &amp; Jerry&#x27;s &quot;Best&quot;"));
    }

    #[test]
    fn given_scalar_placeholders_when_rendering_then_each_substituted_with_context_value() {
        let ctx = info_page_context_with_streams(Vec::new());
        let template =
            "{{ station_name }}|{{ first_stream }}|{{ first_mime }}|{{ station_genre }}|{{ station_description }}\
                        |{{ track_artist }}|{{ track_title }}|{{ album }}|{{ bitrate }}|{{ public_url }}\
                        |{{ version }}|{{ listeners }}|{{ uptime }}|{{ cover_src }}";

        let rendered = render_info_page(&ctx, template);

        assert_eq!(
            rendered,
            "Funkstrom FM|/stream|audio/mpeg|Electronic|A radio station|Artist|Track|The Album|320\
             |https://radio.example.com|1.2.3|42|01:02:03|/cover.jpg"
        );
    }

    #[test]
    fn given_track_title_with_markup_when_rendering_then_the_page_carries_text_not_markup() {
        let mut ctx = info_page_context_with_streams(Vec::new());
        ctx.track_title = "<img src=x onerror=alert(1)>".to_string();
        ctx.track_artist = "A & B \"quoted\"".to_string();
        let template = "<h1>{{ track_title }}</h1><p>{{ track_artist }}</p>";

        let rendered = render_info_page(&ctx, template);

        assert_eq!(
            rendered,
            "<h1>&lt;img src=x onerror=alert(1)&gt;</h1><p>A &amp; B &quot;quoted&quot;</p>"
        );
    }

    #[test]
    fn given_quote_in_station_description_when_rendering_attribute_then_value_stays_inside_it() {
        let mut ctx = info_page_context_with_streams(Vec::new());
        ctx.station_description = "\" onload=\"alert(1)".to_string();
        let template = "<meta name=\"description\" content=\"{{ station_description }}\">";

        let rendered = render_info_page(&ctx, template);

        assert_eq!(
            rendered,
            "<meta name=\"description\" content=\"&quot; onload=&quot;alert(1)\">"
        );
    }

    #[test]
    fn given_stream_name_with_markup_when_rendering_the_band_list_then_escaped() {
        let ctx = info_page_context_with_streams(vec![stream_link(
            "<script>alert(1)</script>",
            128,
            "/stream",
        )]);
        let template = "{% for stream in streams %}<b>{{ stream.name }}</b>{% endfor %}";

        let rendered = render_info_page(&ctx, template);

        assert_eq!(rendered, "<b>&lt;script&gt;alert(1)&lt;/script&gt;</b>");
    }
}
