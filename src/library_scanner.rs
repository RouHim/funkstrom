use crate::library_db::{LibraryDatabase, TrackRecord};
use audiotags::Tag;
use log::{debug, info, warn};
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub struct ScanResult {
    pub added: usize,
    pub updated: usize,
    pub deleted: usize,
    pub unchanged: usize,
    pub errors: Vec<String>,
}

pub struct LibraryScanner {
    music_directory: PathBuf,
    db: LibraryDatabase,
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

impl LibraryScanner {
    pub fn new(music_directory: PathBuf, db: LibraryDatabase) -> Self {
        Self {
            music_directory,
            db,
        }
    }

    fn empty_scan_result() -> ScanResult {
        ScanResult {
            added: 0,
            updated: 0,
            deleted: 0,
            unchanged: 0,
            errors: Vec::new(),
        }
    }

    pub fn full_scan(&self) -> Result<ScanResult, Box<dyn Error + Send + Sync>> {
        info!("Starting full library scan in: {:?}", self.music_directory);

        let mut result = Self::empty_scan_result();

        let mut files = Vec::new();
        self.scan_directory_recursive(&self.music_directory, &mut files)?;

        info!("Found {} audio files", files.len());

        let mut tracks = Vec::new();

        for file_path in files {
            match self.process_file(&file_path) {
                Ok(track) => {
                    tracks.push(track);
                }
                Err(e) => {
                    warn!("Failed to process file {:?}: {}", file_path, e);
                    result.errors.push(format!("{:?}: {}", file_path, e));
                }
            }
        }

        match self.db.insert_tracks_batch(&tracks) {
            Ok(_) => {
                result.added = tracks.len();
                info!("Inserted {} tracks in batch", tracks.len());
            }
            Err(e) => {
                warn!(
                    "Batch insert failed: {}, falling back to individual inserts",
                    e
                );
                for track in tracks {
                    match self.db.insert_track(&track) {
                        Ok(_) => {
                            debug!("Added track: {}", track.file_path);
                            result.added += 1;
                        }
                        Err(e) => {
                            warn!("Failed to insert track {}: {}", track.file_path, e);
                            result.errors.push(format!("{}: {}", track.file_path, e));
                        }
                    }
                }
            }
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_secs()
            .to_string();
        self.db.set_metadata("last_full_scan", &now)?;

        info!(
            "Full scan complete: +{} added, {} errors",
            result.added,
            result.errors.len()
        );

        Ok(result)
    }

    pub fn incremental_scan(&self) -> Result<ScanResult, Box<dyn Error + Send + Sync>> {
        info!("Starting incremental library scan");

        let mut result = Self::empty_scan_result();

        let track_keys = self.db.get_track_keys()?;
        let mut existing_map: HashMap<String, (i64, i64)> = track_keys
            .into_iter()
            .map(|(id, file_path, last_modified)| (file_path, (last_modified, id)))
            .collect();

        let mut files = Vec::new();
        self.scan_directory_recursive(&self.music_directory, &mut files)?;

        let mut tracks_to_add = Vec::new();
        let mut tracks_to_update = Vec::new();

        for file_path in files {
            let file_path_str = file_path.to_string_lossy().to_string();

            match self.get_file_mtime(&file_path) {
                Ok(current_mtime) => {
                    if let Some((db_mtime, _)) = existing_map.remove(&file_path_str) {
                        if current_mtime != db_mtime {
                            match self.process_file(&file_path) {
                                Ok(track) => {
                                    tracks_to_update.push(track);
                                }
                                Err(e) => {
                                    warn!("Failed to process file {:?}: {}", file_path, e);
                                    result.errors.push(format!("{:?}: {}", file_path, e));
                                }
                            }
                        } else {
                            result.unchanged += 1;
                        }
                    } else {
                        match self.process_file(&file_path) {
                            Ok(track) => {
                                tracks_to_add.push(track);
                            }
                            Err(e) => {
                                warn!("Failed to process file {:?}: {}", file_path, e);
                                result.errors.push(format!("{:?}: {}", file_path, e));
                            }
                        }
                    }
                }
                Err(e) => {
                    warn!("Failed to get mtime for {:?}: {}", file_path, e);
                    result.errors.push(format!("{:?}: {}", file_path, e));
                }
            }
        }

        if !tracks_to_add.is_empty() {
            match self.db.insert_tracks_batch(&tracks_to_add) {
                Ok(_) => {
                    result.added = tracks_to_add.len();
                    info!("Added {} tracks in batch", tracks_to_add.len());
                }
                Err(e) => {
                    warn!(
                        "Batch insert failed: {}, falling back to individual inserts",
                        e
                    );
                    for track in tracks_to_add {
                        match self.db.insert_track(&track) {
                            Ok(_) => {
                                debug!("Added new track: {}", track.file_path);
                                result.added += 1;
                            }
                            Err(e) => {
                                warn!("Failed to insert track {}: {}", track.file_path, e);
                                result.errors.push(format!("{}: {}", track.file_path, e));
                            }
                        }
                    }
                }
            }
        }

        if !tracks_to_update.is_empty() {
            match self.db.update_tracks_batch(&tracks_to_update) {
                Ok(_) => {
                    result.updated = tracks_to_update.len();
                    info!("Updated {} tracks in batch", tracks_to_update.len());
                }
                Err(e) => {
                    warn!(
                        "Batch update failed: {}, falling back to individual updates",
                        e
                    );
                    for track in tracks_to_update {
                        match self.db.update_track(&track) {
                            Ok(_) => {
                                debug!("Updated track: {}", track.file_path);
                                result.updated += 1;
                            }
                            Err(e) => {
                                warn!("Failed to update track {}: {}", track.file_path, e);
                                result.errors.push(format!("{}: {}", track.file_path, e));
                            }
                        }
                    }
                }
            }
        }

        let deleted_paths: Vec<String> = existing_map.into_keys().collect();

        if !deleted_paths.is_empty() {
            match self.db.delete_tracks_batch(&deleted_paths) {
                Ok(_) => {
                    result.deleted = deleted_paths.len();
                    info!("Deleted {} tracks in batch", deleted_paths.len());
                }
                Err(e) => {
                    warn!(
                        "Batch delete failed: {}, falling back to individual deletes",
                        e
                    );
                    for deleted_path in deleted_paths {
                        match self.db.delete_track(&deleted_path) {
                            Ok(_) => {
                                debug!("Deleted track: {}", deleted_path);
                                result.deleted += 1;
                            }
                            Err(e) => {
                                warn!("Failed to delete track {}: {}", deleted_path, e);
                                result.errors.push(format!("{}: {}", deleted_path, e));
                            }
                        }
                    }
                }
            }
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_secs()
            .to_string();
        self.db.set_metadata("last_incremental_scan", &now)?;

        if result.added > 0 || result.updated > 0 || result.deleted > 0 {
            info!(
                "Incremental scan complete: +{} added, ~{} updated, -{} deleted, {} unchanged, {} errors",
                result.added, result.updated, result.deleted, result.unchanged, result.errors.len()
            );
        } else {
            info!("No library changes detected");
        }

        Ok(result)
    }

    fn scan_directory_recursive(
        &self,
        dir: &Path,
        files: &mut Vec<PathBuf>,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let entries = fs::read_dir(dir)?;

        for entry in entries {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                self.scan_directory_recursive(&path, files)?;
            } else if self.is_audio_file(&path) {
                files.push(path);
            }
        }

        Ok(())
    }

    fn is_audio_file(&self, path: &Path) -> bool {
        if let Some(extension) = path.extension() {
            if let Some(ext_str) = extension.to_str() {
                matches!(
                    ext_str.to_lowercase().as_str(),
                    "mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" | "opus" | "wma"
                )
            } else {
                false
            }
        } else {
            false
        }
    }

    fn process_file(&self, path: &Path) -> Result<TrackRecord, Box<dyn Error + Send + Sync>> {
        let file_path = path.to_string_lossy().to_string();
        let metadata = fs::metadata(path)?;
        let file_size = metadata.len() as i64;
        let last_modified = metadata.modified()?.duration_since(UNIX_EPOCH)?.as_secs() as i64;

        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        let fallback_title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown")
            .to_string();
        let (title, artist, album) = match Tag::new().read_from_path(path) {
            Ok(tag) => {
                let title = tag.title().map(|s| s.to_string()).unwrap_or(fallback_title);
                let artist = tag
                    .artist()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "Unknown Artist".to_string());
                let album = tag
                    .album()
                    .map(|a| a.title.to_string())
                    .unwrap_or_else(|| "Unknown Album".to_string());
                (title, artist, album)
            }
            Err(e) => {
                debug!("Failed to read tags from {:?}: {}", path, e);
                (
                    fallback_title,
                    "Unknown Artist".to_string(),
                    "Unknown Album".to_string(),
                )
            }
        };

        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
        let duration = self.extract_duration_seconds(path);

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
        let path_str = path.to_string_lossy().to_string();

        match Command::new(resolve_ffprobe_path())
            .arg("-v")
            .arg("error")
            .arg("-show_entries")
            .arg("format=duration")
            .arg("-of")
            .arg("default=noprint_wrappers=1:nokey=1")
            .arg(&path_str)
            .output()
        {
            Ok(output) => {
                if output.status.success() {
                    let stdout = String::from_utf8(output.stdout).ok()?;
                    let duration = parse_ffprobe_duration(&stdout);
                    debug!("Extracted duration {:?} seconds from {:?}", duration, path);
                    duration
                } else {
                    warn!(
                        "ffprobe failed with status: {} for {:?} - duration unknown",
                        output.status, path
                    );
                    None
                }
            }
            Err(e) => {
                warn!(
                    "Failed to spawn ffprobe process: {} for {:?} - duration unknown, is ffprobe installed?",
                    e, path
                );
                None
            }
        }
    }

    fn get_file_mtime(&self, path: &Path) -> Result<i64, Box<dyn Error + Send + Sync>> {
        let metadata = fs::metadata(path)?;
        let mtime = metadata.modified()?.duration_since(UNIX_EPOCH)?.as_secs() as i64;
        Ok(mtime)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use tempfile::{NamedTempFile, TempDir};

    fn create_test_db() -> (LibraryDatabase, NamedTempFile) {
        let temp_file = NamedTempFile::new().unwrap();
        let db_path = temp_file.path().to_str().unwrap();
        let db = LibraryDatabase::new(db_path).unwrap();
        db.initialize_schema().unwrap();
        (db, temp_file)
    }

    fn create_test_audio_file(dir: &Path, name: &str) -> PathBuf {
        let file_path = dir.join(name);
        File::create(&file_path).unwrap();
        file_path
    }

    #[test]
    fn given_music_directory_with_files_when_full_scan_then_all_tracks_added_to_database() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        create_test_audio_file(temp_dir.path(), "song1.mp3");
        create_test_audio_file(temp_dir.path(), "song2.flac");
        create_test_audio_file(temp_dir.path(), "song3.ogg");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        let result = scanner.full_scan().unwrap();

        assert_eq!(result.added, 3);
        assert_eq!(result.updated, 0);
        assert_eq!(result.deleted, 0);
        assert_eq!(result.unchanged, 0);

        let tracks = db.get_all_tracks().unwrap();
        assert_eq!(tracks.len(), 3);
    }

    #[test]
    fn given_empty_directory_when_full_scan_then_no_tracks_added() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        let result = scanner.full_scan().unwrap();

        assert_eq!(result.added, 0);
        let tracks = db.get_all_tracks().unwrap();
        assert_eq!(tracks.len(), 0);
    }

    #[test]
    fn given_directory_with_subdirectories_when_full_scan_then_all_tracks_found() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        let sub_dir = temp_dir.path().join("subdir");
        fs::create_dir(&sub_dir).unwrap();

        create_test_audio_file(temp_dir.path(), "song1.mp3");
        create_test_audio_file(&sub_dir, "song2.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        let result = scanner.full_scan().unwrap();

        assert_eq!(result.added, 2);
    }

    #[test]
    fn given_directory_with_non_audio_files_when_full_scan_then_only_audio_files_added() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        create_test_audio_file(temp_dir.path(), "song1.mp3");
        create_test_audio_file(temp_dir.path(), "readme.txt");
        create_test_audio_file(temp_dir.path(), "image.jpg");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        let result = scanner.full_scan().unwrap();

        assert_eq!(result.added, 1);
    }

    #[test]
    fn given_unchanged_files_when_incremental_scan_then_no_changes_detected() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        create_test_audio_file(temp_dir.path(), "song1.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        scanner.full_scan().unwrap();

        let result = scanner.incremental_scan().unwrap();

        assert_eq!(result.added, 0);
        assert_eq!(result.updated, 0);
        assert_eq!(result.deleted, 0);
        assert_eq!(result.unchanged, 1);
    }

    #[test]
    fn given_new_files_when_incremental_scan_then_new_files_added() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        create_test_audio_file(temp_dir.path(), "song1.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        scanner.full_scan().unwrap();

        create_test_audio_file(temp_dir.path(), "song2.mp3");
        create_test_audio_file(temp_dir.path(), "song3.flac");

        let result = scanner.incremental_scan().unwrap();

        assert_eq!(result.added, 2);
        assert_eq!(result.unchanged, 1);

        let tracks = db.get_all_tracks().unwrap();
        assert_eq!(tracks.len(), 3);
    }

    #[test]
    fn given_modified_files_when_incremental_scan_then_files_updated() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        let file_path = create_test_audio_file(temp_dir.path(), "song1.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        scanner.full_scan().unwrap();

        std::thread::sleep(std::time::Duration::from_secs(1));
        let mut file = File::create(&file_path).unwrap();
        file.write_all(b"new content").unwrap();

        let result = scanner.incremental_scan().unwrap();

        assert_eq!(result.updated, 1);
        assert_eq!(result.added, 0);
        assert_eq!(result.deleted, 0);
    }

    #[test]
    fn given_deleted_files_when_incremental_scan_then_files_removed_from_database() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        let file_path = create_test_audio_file(temp_dir.path(), "song1.mp3");
        create_test_audio_file(temp_dir.path(), "song2.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        scanner.full_scan().unwrap();

        fs::remove_file(&file_path).unwrap();

        let result = scanner.incremental_scan().unwrap();

        assert_eq!(result.deleted, 1);
        assert_eq!(result.unchanged, 1);

        let tracks = db.get_all_tracks().unwrap();
        assert_eq!(tracks.len(), 1);
        assert!(tracks[0].file_path.contains("song2.mp3"));
    }

    #[test]
    fn given_mixed_changes_when_incremental_scan_then_all_changes_detected() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        let file_to_delete = create_test_audio_file(temp_dir.path(), "delete.mp3");
        let file_to_modify = create_test_audio_file(temp_dir.path(), "modify.mp3");
        create_test_audio_file(temp_dir.path(), "unchanged.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        scanner.full_scan().unwrap();

        fs::remove_file(&file_to_delete).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let mut file = File::create(&file_to_modify).unwrap();
        file.write_all(b"modified").unwrap();
        create_test_audio_file(temp_dir.path(), "new.mp3");

        let result = scanner.incremental_scan().unwrap();

        assert_eq!(result.added, 1);
        assert_eq!(result.updated, 1);
        assert_eq!(result.deleted, 1);
        assert_eq!(result.unchanged, 1);
    }

    #[test]
    fn given_supported_audio_formats_when_scanning_then_all_formats_recognized() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();

        let formats = ["mp3", "flac", "ogg", "wav", "aac", "m4a", "opus", "wma"];
        for (i, format) in formats.iter().enumerate() {
            create_test_audio_file(temp_dir.path(), &format!("song{}.{}", i, format));
        }

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        let result = scanner.full_scan().unwrap();

        assert_eq!(result.added, 8);
    }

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
    fn given_unreadable_audio_file_when_extracting_duration_then_reports_unknown() {
        let temp_dir = TempDir::new().unwrap();
        // Create a file with no audio content (invalid)
        let test_file = temp_dir.path().join("invalid.mp3");
        let mut file = File::create(&test_file).unwrap();
        file.write_all(b"not audio").unwrap();
        drop(file);

        let scanner = LibraryScanner::new(
            temp_dir.path().to_path_buf(),
            LibraryDatabase::new(":memory:").unwrap(),
        );
        let duration = scanner.extract_duration_seconds(&test_file);

        // An unmeasurable file must stay unknown so the single playback fallback
        // in AudioReader handles it and logs, rather than persisting a fake 180s.
        assert_eq!(duration, None);
    }
}
