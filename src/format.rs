use serde::de::{self, Deserializer};
use serde::Deserialize;
use std::fmt;

/// A stream output format.
///
/// Parsed once from configuration so that every downstream decision — codec,
/// muxer, HTTP `Content-Type`, ICY support, container tags — is answered by
/// this value instead of by re-matching a string in each caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Mp3,
    Aac,
    Opus,
    Ogg,
}

impl Format {
    pub(crate) const NAMES: [&'static str; 4] = ["mp3", "aac", "opus", "ogg"];

    /// Parses a configured format name. Case-insensitive, so `"MP3"` and
    /// `"mp3"` cannot diverge between validation and encoding.
    pub(crate) fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "mp3" => Ok(Self::Mp3),
            "aac" => Ok(Self::Aac),
            "opus" => Ok(Self::Opus),
            "ogg" => Ok(Self::Ogg),
            _ => Err(format!(
                "Unsupported audio format '{}'. Supported formats: {}",
                raw,
                Self::NAMES.join(", ")
            )),
        }
    }

    /// Canonical name, as written back to configuration.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Aac => "aac",
            Self::Opus => "opus",
            Self::Ogg => "ogg",
        }
    }

    /// FFmpeg audio codec name.
    pub(crate) fn codec(self) -> &'static str {
        match self {
            Self::Mp3 => "libmp3lame",
            Self::Aac => "aac",
            Self::Opus => "libopus",
            Self::Ogg => "libvorbis",
        }
    }

    /// FFmpeg muxer name.
    pub(crate) fn muxer(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Aac => "adts",
            Self::Opus => "opus",
            Self::Ogg => "ogg",
        }
    }

    /// HTTP `Content-Type` served for a stream in this format.
    pub(crate) fn mime(self) -> &'static str {
        match self {
            Self::Mp3 => "audio/mpeg",
            Self::Aac => "audio/aac",
            Self::Opus | Self::Ogg => "audio/ogg",
        }
    }

    /// Whether in-band ICY metadata is meaningful for this format.
    pub(crate) fn supports_icy(self) -> bool {
        matches!(self, Self::Mp3 | Self::Aac)
    }

    /// Whether track metadata travels as container comment tags (`-metadata`)
    /// rather than as ICY blocks.
    pub(crate) fn wants_container_tags(self) -> bool {
        matches!(self, Self::Opus | Self::Ogg)
    }

    /// Whether the stream is an Ogg container. These streams restart the
    /// encoder for every track, so the container needs continuity rewriting.
    pub(crate) fn is_ogg(self) -> bool {
        matches!(self, Self::Opus | Self::Ogg)
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Format {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_every_supported_name_when_parsing_then_round_trips() {
        for name in Format::NAMES {
            let parsed = Format::parse(name).expect("supported format should parse");
            assert_eq!(parsed.name(), name);
            assert_eq!(parsed.to_string(), name);
        }
    }

    #[test]
    fn given_uppercase_name_when_parsing_then_normalises_to_same_format() {
        for name in Format::NAMES {
            let upper = name.to_ascii_uppercase();
            assert_eq!(
                Format::parse(&upper),
                Format::parse(name),
                "casing must not change the format: {upper}"
            );
        }
    }

    #[test]
    fn given_unknown_name_when_parsing_then_errors_with_supported_list() {
        let err = Format::parse("flac").expect_err("flac is not an output format");
        assert!(err.contains("Unsupported audio format 'flac'"), "{err}");
        assert!(err.contains("mp3, aac, opus, ogg"), "{err}");
    }

    #[test]
    fn given_each_format_when_asking_codec_then_returns_its_encoder() {
        assert_eq!(Format::Mp3.codec(), "libmp3lame");
        assert_eq!(Format::Aac.codec(), "aac");
        assert_eq!(Format::Opus.codec(), "libopus");
        assert_eq!(Format::Ogg.codec(), "libvorbis");
    }

    #[test]
    fn given_each_format_when_asking_muxer_then_returns_its_container() {
        assert_eq!(Format::Mp3.muxer(), "mp3");
        assert_eq!(Format::Aac.muxer(), "adts");
        assert_eq!(Format::Opus.muxer(), "opus");
        assert_eq!(Format::Ogg.muxer(), "ogg");
    }

    #[test]
    fn given_each_format_when_asking_mime_then_returns_content_type() {
        assert_eq!(Format::Mp3.mime(), "audio/mpeg");
        assert_eq!(Format::Aac.mime(), "audio/aac");
        assert_eq!(Format::Opus.mime(), "audio/ogg");
        assert_eq!(Format::Ogg.mime(), "audio/ogg");
    }

    #[test]
    fn given_each_format_when_asking_for_ogg_then_matches_container() {
        assert!(!Format::Mp3.is_ogg());
        assert!(!Format::Aac.is_ogg());
        assert!(Format::Opus.is_ogg());
        assert!(Format::Ogg.is_ogg());
    }

    #[test]
    fn given_each_format_when_asking_icy_support_then_matches_metadata_carrier() {
        assert!(Format::Mp3.supports_icy());
        assert!(Format::Aac.supports_icy());
        assert!(!Format::Opus.supports_icy());
        assert!(!Format::Ogg.supports_icy());
    }

    #[test]
    fn given_each_format_when_asking_container_tags_then_complements_icy() {
        for format in [Format::Mp3, Format::Aac, Format::Opus, Format::Ogg] {
            assert_ne!(
                format.supports_icy(),
                format.wants_container_tags(),
                "{format} must carry metadata exactly one way"
            );
        }
    }
}
