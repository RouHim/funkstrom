#[cfg(test)]
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct TrackMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub file_path: String,
}

impl TrackMetadata {
    /// Create metadata from filename when tags are unavailable
    #[cfg(test)]
    fn from_filename(path: &Path) -> Self {
        let title = Self::default_title(path);
        let file_path = path.to_string_lossy().to_string();

        Self {
            title,
            artist: "Unknown Artist".to_string(),
            album: "Unknown Album".to_string(),
            file_path,
        }
    }

    /// Get default title from filename
    #[cfg(test)]
    fn default_title(path: &Path) -> String {
        path.file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "Unknown Track".to_string())
    }

    /// Format metadata for ICY (Icecast) protocol.
    ///
    /// The value is sent as `StreamTitle='...'`, so an apostrophe in a title
    /// coming from a third-party feed would close the field early and let the
    /// rest of the title forge `StreamUrl`. Control characters would break the
    /// block for players. The typographic apostrophe keeps names such as
    /// "Guns N' Roses" readable while staying inert.
    pub fn to_icy_metadata(&self) -> String {
        format!("{} - {}", self.artist, self.title)
            .chars()
            .map(|character| match character {
                '\'' => '’',
                control if control.is_control() => ' ',
                plain => plain,
            })
            .collect()
    }

    /// Format metadata as JSON for the public `/current` endpoint.
    ///
    /// Only the file *name* is published. The absolute path would tell any
    /// remote client how the host is laid out and which account runs the
    /// server, and nothing in the API needs it.
    pub fn to_json(&self) -> String {
        let file_name = std::path::Path::new(&self.file_path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();

        serde_json::json!({
            "title": self.title,
            "artist": self.artist,
            "album": self.album,
            "file_name": file_name,
        })
        .to_string()
    }
}

impl Default for TrackMetadata {
    fn default() -> Self {
        Self {
            title: "Unknown Track".to_string(),
            artist: "Unknown Artist".to_string(),
            album: "Unknown Album".to_string(),
            file_path: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_from_filename() {
        let path = PathBuf::from("/music/test_song.mp3");
        let metadata = TrackMetadata::from_filename(&path);

        assert_eq!(metadata.title, "test_song");
        assert_eq!(metadata.artist, "Unknown Artist");
        assert_eq!(metadata.album, "Unknown Album");
    }

    #[test]
    fn test_to_icy_metadata() {
        let metadata = TrackMetadata {
            title: "Test Song".to_string(),
            artist: "Test Artist".to_string(),
            album: "Test Album".to_string(),
            file_path: "/music/test.mp3".to_string(),
        };

        assert_eq!(metadata.to_icy_metadata(), "Test Artist - Test Song");
    }

    #[test]
    fn given_apostrophe_in_metadata_when_formatted_for_icy_then_field_cannot_be_escaped() {
        let metadata = TrackMetadata {
            title: "x';StreamUrl='https://evil/".to_string(),
            artist: "Guns N' Roses".to_string(),
            album: "Test Album".to_string(),
            file_path: "/music/test.mp3".to_string(),
        };

        let icy = metadata.to_icy_metadata();

        assert!(
            !icy.contains('\''),
            "an ASCII quote would end StreamTitle early: {icy}"
        );
        assert!(icy.starts_with("Guns N’ Roses - x’;"));
    }

    #[test]
    fn test_default_title() {
        let path = PathBuf::from("/music/my song.flac");
        let title = TrackMetadata::default_title(&path);
        assert_eq!(title, "my song");
    }

    #[test]
    fn test_to_json_fully_populated() {
        let metadata = TrackMetadata {
            title: "Test Song".to_string(),
            artist: "Test Artist".to_string(),
            album: "Test Album".to_string(),
            file_path: "/music/test.mp3".to_string(),
        };

        // serde_json serializes map keys in sorted order (no preserve_order feature)
        assert_eq!(
            metadata.to_json(),
            "{\"album\":\"Test Album\",\"artist\":\"Test Artist\",\"file_name\":\"test.mp3\",\"title\":\"Test Song\"}"
        );
    }

    #[test]
    fn test_to_json_default() {
        let metadata = TrackMetadata::default();

        assert_eq!(
            metadata.to_json(),
            "{\"album\":\"Unknown Album\",\"artist\":\"Unknown Artist\",\"file_name\":\"\",\"title\":\"Unknown Track\"}"
        );
    }

    #[test]
    fn test_to_json_escapes_quotes_and_backslashes() {
        let metadata = TrackMetadata {
            title: "He said \"hi\"".to_string(),
            artist: "Back\\slash".to_string(),
            album: "Quote\"And\\Both".to_string(),
            file_path: "/mu\"sic/track 1.flac".to_string(),
        };

        assert_eq!(
            metadata.to_json(),
            "{\"album\":\"Quote\\\"And\\\\Both\",\"artist\":\"Back\\\\slash\",\"file_name\":\"track 1.flac\",\"title\":\"He said \\\"hi\\\"\"}"
        );
    }
}
