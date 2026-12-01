use crate::library_db::{FileStat, LibraryDatabase, TrackRecord};
use crate::library_walker::{collect_audio_files, WalkOutcome};
use crate::track_probe::TrackProbe;
use log::{debug, info, warn};
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const SCAN_BATCH_SIZE: usize = 1000;
const SCAN_PROGRESS_INTERVAL: usize = 1000;
const MAX_SCAN_WORKERS: usize = 8;
const MAX_LOGGED_WARNINGS: usize = 10;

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
    probe: TrackProbe,
}

struct ProbeRun<'a> {
    result: &'a mut ScanResult,
    processed: usize,
    logged_errors: usize,
    total: usize,
    started: Instant,
}

impl Clone for LibraryScanner {
    fn clone(&self) -> Self {
        Self {
            music_directory: self.music_directory.clone(),
            db: self.db.clone(),
            // Each scheduled scan gets a fresh warning budget.
            probe: TrackProbe::new(),
        }
    }
}

impl LibraryScanner {
    pub fn new(music_directory: PathBuf, db: LibraryDatabase) -> Self {
        Self {
            music_directory,
            db,
            probe: TrackProbe::new(),
        }
    }

    #[cfg(test)]
    pub fn with_probe(music_directory: PathBuf, db: LibraryDatabase, probe: TrackProbe) -> Self {
        Self {
            music_directory,
            db,
            probe,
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
        let walk = collect_audio_files(&self.music_directory)?;
        let total = walk.files.len();
        info!("Found {} audio files", total);
        result.errors.extend(walk.errors);

        let mut run = ProbeRun {
            result: &mut result,
            processed: 0,
            logged_errors: 0,
            total,
            started: Instant::now(),
        };

        if total > 0 {
            info!(
                "Scanning {} files with {} workers",
                total,
                scan_worker_count(total)
            );
        }

        self.probe_into_batches(&walk.files, Self::commit_added_batch, &mut run);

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
        let mut existing_map: HashMap<String, FileStat> = track_keys.into_iter().collect();

        let WalkOutcome {
            files,
            errors,
            had_directory_errors,
        } = collect_audio_files(&self.music_directory)?;
        result.errors.extend(errors);
        let found_audio_files = !files.is_empty();
        let mut logged_errors = 0usize;

        let mut new_files = Vec::new();
        let mut changed_files = Vec::new();

        for file_path in files {
            let Some(file_path_str) = file_path.to_str() else {
                log_file_error(&mut logged_errors, &file_path, &"skipping non-UTF8 path");
                result
                    .errors
                    .push(format!("{:?}: skipping non-UTF8 path", file_path));
                continue;
            };

            match file_metadata(&file_path) {
                Ok(current_stat) => {
                    if let Some(db_stat) = existing_map.remove(file_path_str) {
                        if current_stat != db_stat {
                            changed_files.push(file_path);
                        } else {
                            result.unchanged += 1;
                        }
                    } else {
                        new_files.push(file_path);
                    }
                }
                Err(error) => {
                    log_file_error(&mut logged_errors, &file_path, &error);
                    result.errors.push(format!("{:?}: {}", file_path, error));
                }
            }
        }

        let total = new_files.len() + changed_files.len();
        let mut run = ProbeRun {
            result: &mut result,
            processed: 0,
            logged_errors,
            total,
            started: Instant::now(),
        };

        if total > 0 {
            info!(
                "Scanning {} changed files with {} workers",
                total,
                scan_worker_count(total)
            );
        }

        self.probe_into_batches(&new_files, Self::commit_added_batch, &mut run);
        self.probe_into_batches(&changed_files, Self::commit_updated_batch, &mut run);

        if had_directory_errors || !found_audio_files {
            if !existing_map.is_empty() {
                warn!(
                    "Skipping deletion of {} tracks: directory walk was incomplete or found no audio files",
                    existing_map.len()
                );
            }
        } else {
            let deleted_paths: Vec<String> = existing_map.into_keys().collect();
            self.commit_deleted_paths(deleted_paths, &mut result);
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

    fn probe_into_batches(
        &self,
        files: &[PathBuf],
        commit: fn(&Self, &mut Vec<TrackRecord>, &mut ScanResult),
        run: &mut ProbeRun,
    ) {
        if files.is_empty() {
            return;
        }

        let mut batch = Vec::with_capacity(SCAN_BATCH_SIZE);
        self.probe_files_parallel(files, |path, probe_result| {
            run.processed += 1;
            match probe_result {
                Ok(track) => {
                    batch.push(track);
                    if batch.len() >= SCAN_BATCH_SIZE {
                        commit(self, &mut batch, &mut *run.result);
                    }
                }
                Err(error) => {
                    log_file_error(&mut run.logged_errors, path, &error);
                    run.result.errors.push(format!("{:?}: {}", path, error));
                }
            }

            if run.processed.is_multiple_of(SCAN_PROGRESS_INTERVAL) {
                log_scan_progress(run.processed, run.total, run.started);
            }
        });
        commit(self, &mut batch, run.result);
    }

    fn probe_files_parallel<F>(&self, files: &[PathBuf], mut on_result: F)
    where
        F: FnMut(&Path, Result<TrackRecord, Box<dyn Error + Send + Sync>>),
    {
        if files.is_empty() {
            return;
        }

        let worker_count = scan_worker_count(files.len());
        let next = AtomicUsize::new(0);
        let (sender, receiver) = crossbeam_channel::unbounded();

        std::thread::scope(|scope| {
            for _ in 0..worker_count {
                let sender = sender.clone();
                let next = &next;
                scope.spawn(move || loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = files.get(index) else {
                        break;
                    };
                    let probe_result = self.probe.probe(path);
                    if sender.send((index, probe_result)).is_err() {
                        break;
                    }
                });
            }
            drop(sender);

            while let Ok((index, probe_result)) = receiver.recv() {
                on_result(&files[index], probe_result);
            }
        });
    }

    fn commit_added_batch(&self, batch: &mut Vec<TrackRecord>, result: &mut ScanResult) {
        if batch.is_empty() {
            return;
        }

        match self.db.insert_tracks_batch(batch) {
            Ok(()) => {
                result.added += batch.len();
                info!("Inserted {} tracks in batch", batch.len());
                batch.clear();
            }
            Err(error) => {
                warn!(
                    "Batch insert failed: {}, falling back to individual inserts",
                    error
                );
                for track in batch.drain(..) {
                    match self.db.insert_track(&track) {
                        Ok(_) => result.added += 1,
                        Err(error) => {
                            warn!("Failed to insert track {}: {}", track.file_path, error);
                            result
                                .errors
                                .push(format!("{}: {}", track.file_path, error));
                        }
                    }
                }
            }
        }
    }

    fn commit_updated_batch(&self, batch: &mut Vec<TrackRecord>, result: &mut ScanResult) {
        if batch.is_empty() {
            return;
        }

        match self.db.update_tracks_batch(batch) {
            Ok(()) => {
                result.updated += batch.len();
                info!("Updated {} tracks in batch", batch.len());
                batch.clear();
            }
            Err(error) => {
                warn!(
                    "Batch update failed: {}, falling back to individual updates",
                    error
                );
                for track in batch.drain(..) {
                    match self.db.update_track(&track) {
                        Ok(_) => result.updated += 1,
                        Err(error) => {
                            warn!("Failed to update track {}: {}", track.file_path, error);
                            result
                                .errors
                                .push(format!("{}: {}", track.file_path, error));
                        }
                    }
                }
            }
        }
    }

    fn commit_deleted_paths(&self, paths: Vec<String>, result: &mut ScanResult) {
        for chunk in paths.chunks(SCAN_BATCH_SIZE) {
            match self.db.delete_tracks_batch(chunk) {
                Ok(()) => {
                    result.deleted += chunk.len();
                    info!("Deleted {} tracks in batch", chunk.len());
                }
                Err(error) => {
                    warn!(
                        "Batch delete failed: {}, falling back to individual deletes",
                        error
                    );
                    for path in chunk {
                        match self.db.delete_track(path) {
                            Ok(_) => result.deleted += 1,
                            Err(error) => {
                                warn!("Failed to delete track {}: {}", path, error);
                                result.errors.push(format!("{}: {}", path, error));
                            }
                        }
                    }
                }
            }
        }
    }
}

fn file_metadata(path: &Path) -> Result<FileStat, Box<dyn Error + Send + Sync>> {
    let metadata = fs::metadata(path)?;
    let modified = metadata.modified()?.duration_since(UNIX_EPOCH)?.as_secs() as i64;
    Ok(FileStat {
        modified,
        size: metadata.len() as i64,
    })
}

fn scan_worker_count(file_count: usize) -> usize {
    let available = std::thread::available_parallelism()
        .map(|parallelism| parallelism.get())
        .unwrap_or(1);
    let workers = (available / 2).clamp(1, MAX_SCAN_WORKERS);
    workers.min(file_count.max(1))
}

fn log_scan_progress(processed: usize, total: usize, started: Instant) {
    let elapsed_seconds = started.elapsed().as_secs_f64().max(0.001);
    let files_per_second = processed as f64 / elapsed_seconds;
    let remaining = total.saturating_sub(processed);
    let eta_seconds = if files_per_second > 0.0 {
        remaining as f64 / files_per_second
    } else {
        0.0
    };

    info!(
        "Scan progress: {}/{} ({:.0}%), {:.1} files/s, ETA {:.0}s",
        processed,
        total,
        100.0 * processed as f64 / total.max(1) as f64,
        files_per_second,
        eta_seconds
    );
}

fn log_file_error(logged_errors: &mut usize, path: &Path, error: &dyn std::fmt::Display) {
    if *logged_errors < MAX_LOGGED_WARNINGS {
        warn!("Failed to process file {:?}: {}", path, error);
    } else {
        debug!("Failed to process file {:?}: {}", path, error);
    }
    *logged_errors += 1;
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
    fn given_same_mtime_but_different_size_when_incremental_scan_then_file_updated() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        let file_path = create_test_audio_file(temp_dir.path(), "song1.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        scanner.full_scan().unwrap();

        let mtime = fs::metadata(&file_path).unwrap().modified().unwrap();
        let mut file = File::create(&file_path).unwrap();
        file.write_all(b"replaced content").unwrap();
        file.set_modified(mtime).unwrap();
        drop(file);

        let result = scanner.incremental_scan().unwrap();

        assert_eq!(result.updated, 1);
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
    fn given_empty_music_directory_when_incremental_scan_then_existing_tracks_are_kept() {
        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        let file_path = create_test_audio_file(temp_dir.path(), "song1.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        scanner.full_scan().unwrap();

        fs::remove_file(&file_path).unwrap();

        let result = scanner.incremental_scan().unwrap();

        assert_eq!(result.deleted, 0);
        assert_eq!(db.track_count().unwrap(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn given_more_files_than_one_batch_when_full_scan_then_each_track_is_added_once() {
        use std::os::unix::fs::PermissionsExt;

        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        for index in 0..=SCAN_BATCH_SIZE {
            create_test_audio_file(temp_dir.path(), &format!("song-{}.mp3", index));
        }

        // Instant probes keep the 1001-file fixture fast.
        let fake_ffprobe = temp_dir.path().join("fake-ffprobe");
        fs::write(&fake_ffprobe, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&fake_ffprobe, fs::Permissions::from_mode(0o755)).unwrap();

        let scanner = LibraryScanner::with_probe(
            temp_dir.path().to_path_buf(),
            db.clone(),
            TrackProbe::with_ffprobe(fake_ffprobe.to_str().unwrap()),
        );
        let result = scanner.full_scan().unwrap();

        assert_eq!(result.added, SCAN_BATCH_SIZE + 1);
        assert!(
            result.errors.is_empty(),
            "unexpected errors: {:?}",
            result.errors
        );
        assert_eq!(db.track_count().unwrap(), SCAN_BATCH_SIZE + 1);
    }

    #[cfg(unix)]
    #[test]
    fn given_unreadable_subdirectory_when_incremental_scan_then_skips_deletion() {
        use std::os::unix::fs::PermissionsExt;

        if running_as_root() {
            return;
        }

        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        let blocked = temp_dir.path().join("blocked");
        fs::create_dir(&blocked).unwrap();
        create_test_audio_file(&blocked, "hidden.mp3");
        create_test_audio_file(temp_dir.path(), "visible.mp3");

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        scanner.full_scan().unwrap();

        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000)).unwrap();
        let result = scanner.incremental_scan().unwrap();
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(result.deleted, 0);
        assert_eq!(db.track_count().unwrap(), 2);
    }

    #[cfg(unix)]
    fn running_as_root() -> bool {
        std::process::Command::new("id")
            .arg("-u")
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|uid| uid.trim() == "0")
            .unwrap_or(false)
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

    #[cfg(unix)]
    #[test]
    fn given_non_utf8_filename_when_full_scan_then_skips_it_and_keeps_scanning() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let (db, _temp_db) = create_test_db();
        let temp_dir = TempDir::new().unwrap();
        create_test_audio_file(temp_dir.path(), "song1.mp3");
        let non_utf8 = temp_dir
            .path()
            .join(OsString::from_vec(b"bad\xff.mp3".to_vec()));
        File::create(&non_utf8).unwrap();

        let scanner = LibraryScanner::new(temp_dir.path().to_path_buf(), db.clone());
        let result = scanner.full_scan().unwrap();

        assert_eq!(result.added, 1);
        assert_eq!(result.errors.len(), 1);
        assert!(result.errors[0].contains("non-UTF8"));
        assert_eq!(db.track_count().unwrap(), 1);
    }
}
