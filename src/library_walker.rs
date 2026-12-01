use log::{debug, warn};
use std::collections::HashSet;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const AUDIO_EXTENSIONS: [&str; 8] = ["mp3", "wav", "flac", "ogg", "aac", "m4a", "opus", "wma"];

/// Maximum number of warnings logged per error class. Large libraries with a
/// broken mount must not flood the log; the total stays visible in `errors`.
const MAX_LOGGED_WARNINGS: usize = 10;

#[derive(Debug, Default)]
pub struct WalkOutcome {
    pub files: Vec<PathBuf>,
    pub errors: Vec<String>,
    /// True when a directory could not be read. The deletion phase must then be
    /// skipped: the missing entries are not proof that the files are gone.
    pub had_directory_errors: bool,
}

/// Walk `root` recursively and collect audio files.
///
/// Only an unreadable root is fatal. Errors below the root are recorded and the
/// walk continues. Directory symlinks are followed, but a canonical-path
/// ancestor stack stops cycles.
pub fn collect_audio_files(root: &Path) -> Result<WalkOutcome, Box<dyn Error + Send + Sync>> {
    let mut state = WalkState::default();
    walk(root, true, &mut state)?;
    Ok(state.outcome)
}

#[derive(Default)]
struct WalkState {
    outcome: WalkOutcome,
    directory_error_warnings: usize,
    entry_error_warnings: usize,
    cycle_warnings: usize,
    /// Canonical directories on the current recursion stack: stops symlink cycles.
    ancestors: HashSet<PathBuf>,
}

fn walk(
    dir: &Path,
    is_root: bool,
    state: &mut WalkState,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let canonical = match fs::canonicalize(dir) {
        Ok(path) => path,
        Err(error) => {
            if is_root {
                return Err(format!("Cannot resolve music directory {:?}: {}", dir, error).into());
            }
            record_directory_error(dir, &error, state);
            return Ok(());
        }
    };

    if state.ancestors.contains(&canonical) {
        if state.cycle_warnings < MAX_LOGGED_WARNINGS {
            warn!("Skipping symlink cycle at {:?}", dir);
            state.cycle_warnings += 1;
        } else {
            debug!("Skipping symlink cycle at {:?}", dir);
        }
        return Ok(());
    }

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            if is_root {
                return Err(format!("Cannot read music directory {:?}: {}", dir, error).into());
            }
            record_directory_error(dir, &error, state);
            return Ok(());
        }
    };

    state.ancestors.insert(canonical.clone());
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                record_directory_error(dir, &error, state);
                continue;
            }
        };

        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                record_entry_error(&path, &error, state);
                continue;
            }
        };

        if file_type.is_dir() {
            walk(&path, false, state)?;
        } else if file_type.is_symlink() {
            match fs::metadata(&path) {
                Ok(metadata) if metadata.is_dir() => walk(&path, false, state)?,
                Ok(_) => push_audio_file(path, state),
                Err(error) => record_entry_error(&path, &error, state),
            }
        } else {
            push_audio_file(path, state);
        }
    }
    state.ancestors.remove(&canonical);

    Ok(())
}

fn push_audio_file(path: PathBuf, state: &mut WalkState) {
    if is_audio_file(&path) {
        state.outcome.files.push(path);
    }
}

fn record_directory_error(dir: &Path, error: &io::Error, state: &mut WalkState) {
    state.outcome.had_directory_errors = true;
    state.outcome.errors.push(format!("{:?}: {}", dir, error));

    if state.directory_error_warnings < MAX_LOGGED_WARNINGS {
        warn!("Skipping unreadable directory {:?}: {}", dir, error);
        state.directory_error_warnings += 1;
    } else {
        debug!("Skipping unreadable directory {:?}: {}", dir, error);
    }
}

fn record_entry_error(path: &Path, error: &io::Error, state: &mut WalkState) {
    state.outcome.errors.push(format!("{:?}: {}", path, error));

    if state.entry_error_warnings < MAX_LOGGED_WARNINGS {
        warn!("Skipping unreadable entry {:?}: {}", path, error);
        state.entry_error_warnings += 1;
    } else {
        debug!("Skipping unreadable entry {:?}: {}", path, error);
    }
}

fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| AUDIO_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use tempfile::TempDir;

    #[test]
    fn given_mixed_extensions_when_collecting_then_only_audio_files_are_kept() {
        let temp_dir = TempDir::new().unwrap();
        File::create(temp_dir.path().join("song.mp3")).unwrap();
        File::create(temp_dir.path().join("SONG.FLAC")).unwrap();
        File::create(temp_dir.path().join("readme.txt")).unwrap();

        let outcome = collect_audio_files(temp_dir.path()).unwrap();

        assert_eq!(outcome.files.len(), 2);
        assert!(outcome.errors.is_empty());
        assert!(!outcome.had_directory_errors);
    }

    #[cfg(unix)]
    #[test]
    fn given_directory_symlink_cycle_when_collecting_then_walk_terminates() {
        let temp_dir = TempDir::new().unwrap();
        File::create(temp_dir.path().join("song.mp3")).unwrap();
        std::os::unix::fs::symlink(".", temp_dir.path().join("loop")).unwrap();

        let outcome = collect_audio_files(temp_dir.path()).unwrap();

        assert_eq!(outcome.files.len(), 1);
        assert!(!outcome.had_directory_errors);
    }

    #[cfg(unix)]
    #[test]
    fn given_broken_symlink_when_collecting_then_error_is_recorded_and_walk_continues() {
        let temp_dir = TempDir::new().unwrap();
        File::create(temp_dir.path().join("song.mp3")).unwrap();
        std::os::unix::fs::symlink(
            temp_dir.path().join("missing.mp3"),
            temp_dir.path().join("broken.mp3"),
        )
        .unwrap();

        let outcome = collect_audio_files(temp_dir.path()).unwrap();

        assert_eq!(outcome.files.len(), 1);
        assert_eq!(outcome.errors.len(), 1);
        // A broken file is not a directory error: deletions stay allowed.
        assert!(!outcome.had_directory_errors);
    }

    #[cfg(unix)]
    #[test]
    fn given_non_utf8_audio_filename_when_collecting_then_file_is_returned_for_the_probe() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let temp_dir = TempDir::new().unwrap();
        let name = OsString::from_vec(b"bad\xff.mp3".to_vec());
        File::create(temp_dir.path().join(&name)).unwrap();

        let outcome = collect_audio_files(temp_dir.path()).unwrap();

        assert_eq!(outcome.files.len(), 1);
        assert!(!outcome.had_directory_errors);
    }

    #[cfg(unix)]
    #[test]
    fn given_unreadable_subdirectory_when_collecting_then_skips_it_and_flags_directory_error() {
        use std::os::unix::fs::PermissionsExt;

        if running_as_root() {
            return;
        }

        let temp_dir = TempDir::new().unwrap();
        File::create(temp_dir.path().join("song.mp3")).unwrap();
        let blocked = temp_dir.path().join("blocked");
        fs::create_dir(&blocked).unwrap();
        File::create(blocked.join("hidden.mp3")).unwrap();
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000)).unwrap();

        let outcome = collect_audio_files(temp_dir.path()).unwrap();

        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(outcome.files.len(), 1);
        assert_eq!(outcome.errors.len(), 1);
        assert!(outcome.had_directory_errors);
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
}
