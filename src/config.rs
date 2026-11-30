use crate::format::Format;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub server: ServerConfig,
    pub library: LibraryConfig,
    pub station: StationConfig,
    /// Keyed by name: a sorted map keeps stream startup order, the info page's
    /// default player stream, and the startup log stable across restarts.
    pub stream: BTreeMap<String, StreamConfig>,
    pub schedule: Option<ScheduleConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ServerConfig {
    pub port: u16,
    pub public_url: Option<String>,
    pub ffmpeg_path: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct LibraryConfig {
    pub music_directory: String,
    pub shuffle: bool,
}

#[derive(Debug, Deserialize, Clone)]
pub struct StationConfig {
    pub name: String,
    pub description: String,
    pub genre: String,
}

/// Configuration for an individual audio stream.
///
/// The format is parsed when the configuration is loaded, so an unsupported
/// name fails startup instead of being silently encoded as mp3.
/// Stream names must contain only alphanumeric characters, underscores, or hyphens
#[derive(Debug, Deserialize, Clone)]
pub struct StreamConfig {
    pub bitrate: u32,
    pub format: Format,
    pub sample_rate: u32,
    pub channels: u8,
    pub enabled: bool,
}

impl StreamConfig {
    /// Validates the stream configuration
    pub fn validate(&self) -> Result<(), String> {
        // Validate bitrate
        if self.bitrate < 32 || self.bitrate > 320 {
            return Err(format!(
                "Bitrate {} is out of range. Valid range: 32-320 kbps",
                self.bitrate
            ));
        }

        // Validate sample rate
        match self.sample_rate {
            8000 | 11025 | 16000 | 22050 | 32000 | 44100 | 48000 => {},
            _ => return Err(format!("Unsupported sample rate {}. Valid rates: 8000, 11025, 16000, 22050, 32000, 44100, 48000", self.sample_rate))
        }

        // Validate channels
        if self.channels != 1 && self.channels != 2 {
            return Err(format!(
                "Invalid channel count {}. Valid values: 1 (mono) or 2 (stereo)",
                self.channels
            ));
        }

        Ok(())
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct ScheduleConfig {
    pub programs: Vec<ScheduleProgram>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ScheduleProgram {
    pub name: String,
    pub active: bool,
    pub cron: String,
    pub duration: String,
    #[serde(rename = "type")]
    pub program_type: Option<String>,
    pub playlist: Option<String>,
    pub genres: Option<Vec<String>>,
}

impl ScheduleProgram {
    /// Returns the program type, defaulting to "playlist" if not specified
    pub fn get_type(&self) -> ProgramType {
        match self.program_type.as_deref() {
            Some("liveset") => ProgramType::Liveset,
            _ => {
                // Default to playlist if type is not specified or is "playlist"
                ProgramType::Playlist
            }
        }
    }

    /// Validates the program configuration
    pub fn validate(&self) -> Result<(), String> {
        match self.get_type() {
            ProgramType::Playlist => {
                if self.playlist.is_none() {
                    return Err("Playlist programs must specify a 'playlist' field".to_string());
                }
            }
            ProgramType::Liveset => {
                if self.genres.is_none() {
                    return Err(
                        "Liveset programs must specify a 'genres' field (use empty array [] for all genres)"
                            .to_string(),
                    );
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProgramType {
    Playlist,
    Liveset,
}

impl Config {
    pub fn from_file(path: &PathBuf) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let content = fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;

        // Validate stream configuration
        config.validate()?;

        Ok(config)
    }

    /// Validates the entire configuration
    fn validate(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // Check for empty stream configuration
        if self.stream.is_empty() {
            return Err("No streams configured. At least one stream must be defined in [stream.NAME] section".into());
        }

        // Validate stream names and configurations
        for (name, stream_config) in &self.stream {
            // Validate stream name
            if name.is_empty() {
                return Err("Stream name cannot be empty".into());
            }

            if !name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
            {
                return Err(format!(
                    "Invalid stream name '{}'. Stream names must contain only alphanumeric characters, underscores, or hyphens",
                    name
                ).into());
            }

            // Validate stream configuration
            stream_config
                .validate()
                .map_err(|e| format!("Stream '{}': {}", name, e))?;
        }

        // Check that at least one stream is enabled
        if !self.stream.values().any(|s| s.enabled) {
            return Err("At least one stream must be enabled".into());
        }

        Ok(())
    }
}

impl Default for Config {
    fn default() -> Self {
        let mut streams = BTreeMap::new();
        streams.insert(
            "default".to_string(),
            StreamConfig {
                bitrate: 128,
                format: Format::Mp3,
                sample_rate: 44100,
                channels: 2,
                enabled: true,
            },
        );

        Self {
            server: ServerConfig {
                port: 8284,
                public_url: None,
                ffmpeg_path: None,
            },
            library: LibraryConfig {
                music_directory: "/path/to/music".to_string(),
                shuffle: true,
            },
            station: StationConfig {
                name: "My Radio Station".to_string(),
                description: "Great music 24/7".to_string(),
                genre: "Various".to_string(),
            },
            stream: streams,
            schedule: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_stream_config_validation_valid() {
        let config = StreamConfig {
            bitrate: 128,
            format: Format::Mp3,
            sample_rate: 44100,
            channels: 2,
            enabled: true,
        };

        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_stream_config_validation_invalid_bitrate() {
        let config = StreamConfig {
            bitrate: 512,
            format: Format::Mp3,
            sample_rate: 44100,
            channels: 2,
            enabled: true,
        };

        let result = config.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("out of range"));
    }

    #[test]
    fn test_stream_config_validation_invalid_sample_rate() {
        let config = StreamConfig {
            bitrate: 128,
            format: Format::Mp3,
            sample_rate: 99999,
            channels: 2,
            enabled: true,
        };

        let result = config.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Unsupported sample rate"));
    }

    #[test]
    fn test_stream_config_validation_invalid_channels() {
        let config = StreamConfig {
            bitrate: 128,
            format: Format::Mp3,
            sample_rate: 44100,
            channels: 5,
            enabled: true,
        };

        let result = config.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Invalid channel count"));
    }

    #[test]
    fn test_config_validation_empty_streams() {
        let mut config = Config::default();
        config.stream.clear();

        let result = config.validate();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("No streams configured"));
    }

    #[test]
    fn test_config_validation_invalid_stream_name() {
        let mut config = Config::default();
        config.stream.clear();
        config.stream.insert(
            "test@stream".to_string(),
            StreamConfig {
                bitrate: 128,
                format: Format::Mp3,
                sample_rate: 44100,
                channels: 2,
                enabled: true,
            },
        );

        let result = config.validate();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Invalid stream name"));
    }

    #[test]
    fn test_config_validation_all_streams_disabled() {
        let mut config = Config::default();
        for stream in config.stream.values_mut() {
            stream.enabled = false;
        }

        let result = config.validate();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("At least one stream must be enabled"));
    }

    #[test]
    fn test_config_from_file_valid() {
        let toml_content = r#"
[server]
port = 8284
public_url = "http://example.com:8284"

[library]
music_directory = "/music"
shuffle = true

[station]
name = "Test Radio"
description = "Test Description"
genre = "Test"

[stream.high]
bitrate = 320
format = "mp3"
sample_rate = 48000
channels = 2
enabled = true

[stream.low]
bitrate = 64
format = "aac"
sample_rate = 22050
channels = 1
enabled = true
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(toml_content.as_bytes()).unwrap();
        temp_file.flush().unwrap();

        let config = Config::from_file(&temp_file.path().to_path_buf());
        assert!(config.is_ok());

        let config = config.unwrap();
        assert_eq!(config.stream.len(), 2);
        assert!(config.stream.contains_key("high"));
        assert!(config.stream.contains_key("low"));
    }

    #[test]
    fn test_config_from_file_validation_error() {
        let toml_content = r#"
[server]
port = 8284
public_url = "http://example.com:8284"

[library]
music_directory = "/music"
shuffle = true

[station]
name = "Test Radio"
description = "Test Description"
genre = "Test"

[stream.invalid@name]
bitrate = 128
format = "mp3"
sample_rate = 44100
channels = 2
enabled = true
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(toml_content.as_bytes()).unwrap();
        temp_file.flush().unwrap();

        let config = Config::from_file(&temp_file.path().to_path_buf());
        assert!(config.is_err());
    }

    #[test]
    fn test_multiple_formats_validation() {
        for format in Format::NAMES {
            let config = StreamConfig {
                bitrate: 128,
                format: Format::parse(format).expect("declared format should parse"),
                sample_rate: 44100,
                channels: 2,
                enabled: true,
            };
            assert!(
                config.validate().is_ok(),
                "Format {} should be valid",
                format
            );
        }
    }

    #[test]
    fn given_uppercase_format_in_config_file_when_loaded_then_keeps_that_format() {
        let toml_content = r#"
[server]
port = 3002

[library]
music_directory = "/music"
shuffle = false

[stream.odd]
bitrate = 192
format = "OGG"
sample_rate = 44100
channels = 2
enabled = true

[station]
name = "Case Test"
description = "desc"
genre = "Test"
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(toml_content.as_bytes()).unwrap();
        temp_file.flush().unwrap();

        let config = Config::from_file(&temp_file.path().to_path_buf())
            .expect("uppercase format must load, not silently degrade");
        assert_eq!(config.stream["odd"].format, Format::Ogg);
        assert_eq!(config.stream["odd"].format.mime(), "audio/ogg");
    }

    #[test]
    fn given_unsupported_format_in_config_file_when_loaded_then_fails_at_startup() {
        let toml_content = r#"
[server]
port = 3002

[library]
music_directory = "/music"
shuffle = false

[stream.odd]
bitrate = 192
format = "flac"
sample_rate = 44100
channels = 2
enabled = true

[station]
name = "Format Test"
description = "desc"
genre = "Test"
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(toml_content.as_bytes()).unwrap();
        temp_file.flush().unwrap();

        let err = Config::from_file(&temp_file.path().to_path_buf())
            .expect_err("an unsupported output format must fail at load");
        assert!(
            err.to_string().contains("Unsupported audio format"),
            "expected format error, got: {err}"
        );
    }

    #[test]
    fn test_valid_stream_names() {
        let mut config = Config::default();

        // Test valid names
        for name in &["stream1", "high-quality", "low_bitrate", "Stream_123"] {
            config.stream.clear();
            config.stream.insert(
                name.to_string(),
                StreamConfig {
                    bitrate: 128,
                    format: Format::Mp3,
                    sample_rate: 44100,
                    channels: 2,
                    enabled: true,
                },
            );
            assert!(
                config.validate().is_ok(),
                "Stream name '{}' should be valid",
                name
            );
        }
    }

    #[test]
    fn test_playlist_program_validation_success() {
        let program = ScheduleProgram {
            name: "test".to_string(),
            active: true,
            cron: "0 0 * * * *".to_string(),
            duration: "30m".to_string(),
            program_type: Some("playlist".to_string()),
            playlist: Some("test.m3u".to_string()),
            genres: None,
        };

        assert!(program.validate().is_ok());
    }

    #[test]
    fn test_playlist_program_validation_missing_playlist() {
        let program = ScheduleProgram {
            name: "test".to_string(),
            active: true,
            cron: "0 0 * * * *".to_string(),
            duration: "30m".to_string(),
            program_type: Some("playlist".to_string()),
            playlist: None,
            genres: None,
        };

        let result = program.validate();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .contains("must specify a 'playlist' field"));
    }

    #[test]
    fn test_liveset_program_validation_success() {
        let program = ScheduleProgram {
            name: "test".to_string(),
            active: true,
            cron: "0 0 * * * *".to_string(),
            duration: "30m".to_string(),
            program_type: Some("liveset".to_string()),
            playlist: None,
            genres: Some(vec!["techno".to_string(), "house".to_string()]),
        };

        assert!(program.validate().is_ok());
    }

    #[test]
    fn test_liveset_program_validation_empty_genres() {
        let program = ScheduleProgram {
            name: "test".to_string(),
            active: true,
            cron: "0 0 * * * *".to_string(),
            duration: "30m".to_string(),
            program_type: Some("liveset".to_string()),
            playlist: None,
            genres: Some(vec![]),
        };

        assert!(program.validate().is_ok());
    }

    #[test]
    fn test_liveset_program_validation_missing_genres() {
        let program = ScheduleProgram {
            name: "test".to_string(),
            active: true,
            cron: "0 0 * * * *".to_string(),
            duration: "30m".to_string(),
            program_type: Some("liveset".to_string()),
            playlist: None,
            genres: None,
        };

        let result = program.validate();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .contains("must specify a 'genres' field"));
    }

    #[test]
    fn test_program_type_defaults_to_playlist() {
        let program = ScheduleProgram {
            name: "test".to_string(),
            active: true,
            cron: "0 0 * * * *".to_string(),
            duration: "30m".to_string(),
            program_type: None,
            playlist: Some("test.m3u".to_string()),
            genres: None,
        };

        assert_eq!(program.get_type(), ProgramType::Playlist);
    }

    #[test]
    fn test_program_type_liveset() {
        let program = ScheduleProgram {
            name: "test".to_string(),
            active: true,
            cron: "0 0 * * * *".to_string(),
            duration: "30m".to_string(),
            program_type: Some("liveset".to_string()),
            playlist: None,
            genres: Some(vec![]),
        };

        assert_eq!(program.get_type(), ProgramType::Liveset);
    }

    #[test]
    fn test_example_config_file_is_valid() {
        // Test that config.toml.example parses correctly
        let config_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config.toml.example");

        assert!(
            config_path.exists(),
            "config.toml.example must exist at {:?} - this test is the only contract on the shipped example",
            config_path
        );

        let result = Config::from_file(&config_path);

        match &result {
            Ok(config) => {
                // Verify schedule section exists and programs are valid
                if let Some(schedule) = &config.schedule {
                    let mut has_liveset_program = false;
                    let mut has_playlist_program = false;

                    for program in &schedule.programs {
                        // Validate each program
                        assert!(
                            program.validate().is_ok(),
                            "Program '{}' validation failed: {:?}",
                            program.name,
                            program.validate().err()
                        );

                        // The shipped example must use cron syntax the scheduler
                        // actually accepts; every documented example once used the
                        // five-field crontab order and was rejected at startup.
                        assert!(
                            program.cron.parse::<cron::Schedule>().is_ok(),
                            "Program '{}' has a cron expression the scheduler rejects: {:?}",
                            program.name,
                            program.cron
                        );

                        // Track program types found
                        match program.get_type() {
                            ProgramType::Liveset => {
                                has_liveset_program = true;
                                assert!(
                                    program.genres.is_some(),
                                    "Liveset program '{}' should have genres field",
                                    program.name
                                );
                            }
                            ProgramType::Playlist => {
                                has_playlist_program = true;
                                assert!(
                                    program.playlist.is_some(),
                                    "Playlist program '{}' should have playlist field",
                                    program.name
                                );
                            }
                        }
                    }

                    // Ensure example config demonstrates both program types
                    assert!(
                        has_liveset_program,
                        "Example config should include at least one liveset program"
                    );
                    assert!(
                        has_playlist_program,
                        "Example config should include at least one playlist program"
                    );
                }
            }
            Err(e) => {
                panic!("config.toml.example failed to parse: {}", e);
            }
        }
    }

    #[test]
    fn test_public_url_parsed_from_toml() {
        let toml_content = r#"
[server]
port = 8284
public_url = "http://radio.example.com:8284"

[library]
music_directory = "/music"
shuffle = true

[station]
name = "Test Radio"
description = "Test Description"
genre = "Test"

[stream.default]
bitrate = 128
format = "mp3"
sample_rate = 44100
channels = 2
enabled = true
"#;
        let config: Config = toml::from_str(toml_content).unwrap();
        assert_eq!(
            config.server.public_url,
            Some("http://radio.example.com:8284".to_string())
        );
    }

    #[test]
    fn test_public_url_missing_is_none() {
        let toml_content = r#"
[server]
port = 8284

[library]
music_directory = "/music"
shuffle = true

[station]
name = "Test Radio"
description = "Test Description"
genre = "Test"

[stream.default]
bitrate = 128
format = "mp3"
sample_rate = 44100
channels = 2
enabled = true
"#;
        let config: Config = toml::from_str(toml_content).unwrap();
        assert_eq!(config.server.public_url, None);
    }

    #[test]
    fn given_streams_declared_out_of_order_when_parsed_then_iteration_order_is_alphabetical() {
        let toml_content = r#"
[server]
port = 8284

[library]
music_directory = "/music"
shuffle = true

[station]
name = "Test Radio"
description = "Test Description"
genre = "Test"

[stream.zeta]
bitrate = 128
format = "mp3"
sample_rate = 44100
channels = 2
enabled = true

[stream.alpha]
bitrate = 320
format = "mp3"
sample_rate = 48000
channels = 2
enabled = true

[stream.mike]
bitrate = 160
format = "ogg"
sample_rate = 48000
channels = 2
enabled = true
"#;
        let config: Config = toml::from_str(toml_content).unwrap();

        // The first stream becomes the page's default player and the lead band
        // row, so the order must not depend on hash iteration.
        let order: Vec<&str> = config.stream.keys().map(String::as_str).collect();
        assert_eq!(order, ["alpha", "mike", "zeta"]);
    }
}
