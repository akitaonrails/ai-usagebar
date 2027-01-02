//! Empty directory locks shared with the Qwen CLI's proper-lockfile.
use crate::error::{AppError, Result};
#[cfg(not(unix))]
use std::sync::{Mutex, PoisonError};
use std::{
    fs::{self, File, FileTimes},
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

const STALE: Duration = Duration::from_secs(60);
const HEARTBEAT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(250);
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(20);
pub fn lock_dir_for(target: &Path) -> PathBuf {
    let mut dir = target.as_os_str().to_os_string();
    dir.push(".lock");
    PathBuf::from(dir)
}

#[cfg(unix)]
type Owner = Arc<File>;
#[cfg(not(unix))]
type Owner = Arc<Mutex<Option<SystemTime>>>;

#[derive(Debug)]
pub struct OauthLock {
    dir: PathBuf,
    owner: Owner,
    heartbeat: tokio::task::JoinHandle<()>,
}

fn open_dir(dir: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS | FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES
        options.custom_flags(0x0200_0000).access_mode(0x0180);
    }
    options.open(dir)
}

// Keeping the original directory open prevents inode reuse while the guard is
// alive. Heartbeats update that handle, never a replacement path.
#[cfg(unix)]
fn owns(dir: &Path, owner: &Owner) -> bool {
    use std::os::unix::fs::MetadataExt;
    let (Ok(current), Ok(held)) = (fs::symlink_metadata(dir), owner.metadata()) else {
        return false;
    };
    (current.dev(), current.ino()) == (held.dev(), held.ino())
}

#[cfg(unix)]
fn open_owner(dir: &Path) -> Result<Owner> {
    open_dir(dir)
        .map(Arc::new)
        .map_err(|e| AppError::io_at(dir, e))
}

#[cfg(unix)]
fn touch(dir: &Path, owner: &Owner) -> bool {
    owns(dir, owner)
        && owner
            .set_times(FileTimes::new().set_modified(SystemTime::now()))
            .is_ok()
}

#[cfg(unix)]
fn release(dir: &Path, owner: &Owner) {
    if owns(dir, owner) {
        let _ = fs::remove_dir(dir);
    }
}

// On Windows/NTFS, keeping an open handle to the lock directory leaves it in a
// delete-pending state after `remove_dir` until every handle closes, causing
// subsequent `create_dir` calls to fail with `ERROR_ACCESS_DENIED`. Track the
// expected mtime instead and open the directory transiently only inside
// `touch()`, closing the handle before releasing the mutex.
#[cfg(not(unix))]
fn current_mtime(dir: &Path) -> Option<SystemTime> {
    fs::symlink_metadata(dir).ok()?.modified().ok()
}

#[cfg(not(unix))]
fn open_owner(dir: &Path) -> Result<Owner> {
    let modified = fs::symlink_metadata(dir)
        .and_then(|m| m.modified())
        .map_err(|e| AppError::io_at(dir, e))?;
    Ok(Arc::new(Mutex::new(Some(modified))))
}

#[cfg(not(unix))]
fn touch(dir: &Path, owner: &Owner) -> bool {
    let mut guard = owner.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(expected) = *guard else {
        return false;
    };
    if current_mtime(dir) != Some(expected) {
        return false;
    }
    let Ok(file) = open_dir(dir) else {
        return false;
    };
    if file.metadata().and_then(|m| m.modified()).ok() != Some(expected) {
        return false;
    }
    let now = SystemTime::now();
    if file.set_times(FileTimes::new().set_modified(now)).is_err() {
        return false;
    }
    let updated = file.metadata().and_then(|m| m.modified()).unwrap_or(now);
    drop(file);
    *guard = Some(updated);
    true
}

#[cfg(not(unix))]
fn release(dir: &Path, owner: &Owner) {
    let mut guard = owner.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(expected) = guard.take()
        && current_mtime(dir) == Some(expected)
    {
        let _ = fs::remove_dir(dir);
    }
}

impl Drop for OauthLock {
    fn drop(&mut self) {
        self.heartbeat.abort();
        release(&self.dir, &self.owner);
    }
}

fn hold(dir: PathBuf) -> Result<OauthLock> {
    let owner = open_owner(&dir)?;
    let heartbeat_owner = owner.clone();
    let path = dir.clone();
    let heartbeat = tokio::spawn(async move {
        loop {
            tokio::time::sleep(HEARTBEAT).await;
            if !touch(&path, &heartbeat_owner) {
                break;
            }
        }
    });
    Ok(OauthLock {
        dir,
        owner,
        heartbeat,
    })
}

pub async fn acquire(target: &Path) -> Result<OauthLock> {
    acquire_with(target, ACQUIRE_TIMEOUT, STALE, POLL).await
}

/// Seam for tests: they pass a tiny `stale`/`poll` so the steal path does not
/// need a full wall-clock wait.
pub async fn acquire_with(
    target: &Path,
    timeout: Duration,
    stale: Duration,
    poll: Duration,
) -> Result<OauthLock> {
    let dir = lock_dir_for(target);
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| AppError::io_at(parent, e))?;
    }

    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        match std::fs::create_dir(&dir) {
            Ok(()) => return hold(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if is_stale(&dir, stale) {
                    // Best-effort steal: losing the race just means another
                    // process took it over first, and the next loop waits.
                    let _ = std::fs::remove_dir(&dir);
                }
            }
            Err(e) => return Err(AppError::io_at(&dir, e)),
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(AppError::Transport(format!(
                "timed out waiting for the Qwen Code CLI credential lock at {}",
                crate::display::sanitize_untrusted_path(&dir)
            )));
        }
        tokio::time::sleep(poll).await;
    }
}

fn is_stale(dir: &Path, stale: Duration) -> bool {
    let Ok(modified) = std::fs::metadata(dir).and_then(|m| m.modified()) else {
        // No mtime to trust: leave the lock alone rather than steal blindly.
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age > stale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn target(td: &TempDir) -> PathBuf {
        td.path()
            .join("oauth")
            .join("subscription_credentials.json")
    }

    #[test]
    fn lock_dir_matches_proper_lockfile_naming() {
        assert_eq!(
            lock_dir_for(Path::new("/home/u/.qwen/subscription_credentials.json")),
            PathBuf::from("/home/u/.qwen/subscription_credentials.json.lock")
        );
    }

    #[tokio::test]
    async fn acquire_creates_the_lock_directory_and_drop_removes_it() {
        let td = TempDir::new().unwrap();
        let target = target(&td);
        let dir = lock_dir_for(&target);
        {
            let _lock = acquire_with(&target, Duration::from_secs(1), STALE, POLL)
                .await
                .unwrap();
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        }
        assert!(!dir.exists());
    }

    #[tokio::test]
    async fn a_fresh_foreign_lock_is_waited_out_not_stolen() {
        let td = TempDir::new().unwrap();
        let target = target(&td);
        let dir = lock_dir_for(&target);
        std::fs::create_dir_all(&dir).unwrap();

        let err = acquire_with(
            &target,
            Duration::from_millis(60),
            Duration::from_secs(3_600),
            Duration::from_millis(10),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::Transport(_)), "{err:?}");
        assert!(dir.is_dir(), "a live peer's lock must survive");
    }

    #[tokio::test]
    async fn an_abandoned_lock_is_stolen_once_stale() {
        let td = TempDir::new().unwrap();
        let target = target(&td);
        let dir = lock_dir_for(&target);
        std::fs::create_dir_all(&dir).unwrap();

        let lock = acquire_with(
            &target,
            Duration::from_secs(2),
            Duration::ZERO,
            Duration::from_millis(10),
        )
        .await
        .unwrap();
        assert!(dir.is_dir());
        drop(lock);
        assert!(!dir.exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn heartbeat_keeps_directory_empty_and_respects_replacement() {
        let td = TempDir::new().unwrap();
        let path = target(&td);
        let lock = acquire(&path).await.unwrap();
        assert!(touch(&lock.dir, &lock.owner));
        fs::remove_dir(&lock.dir).unwrap();
        fs::create_dir(&lock.dir).unwrap();
        assert!(!touch(&lock.dir, &lock.owner));
        drop(lock);
        assert!(lock_dir_for(&path).is_dir());
    }
    #[tokio::test]
    async fn drop_releases_lock_for_immediate_reacquire_after_touch() {
        let td = TempDir::new().unwrap();
        let path = target(&td);
        let lock = acquire(&path).await.unwrap();
        assert!(touch(&lock.dir, &lock.owner));
        drop(lock);
        assert!(!lock_dir_for(&path).exists());

        let reacquired = acquire_with(&path, Duration::from_secs(1), STALE, POLL)
            .await
            .unwrap();
        drop(reacquired);
        assert!(!lock_dir_for(&path).exists());
    }

    #[tokio::test]
    async fn future_probe_mtime_is_fresh() {
        let td = TempDir::new().unwrap();
        let path = td.path().join("credentials");
        let dir = lock_dir_for(&path);
        fs::create_dir(&dir).unwrap();
        let file = open_dir(&dir).unwrap();
        file.set_times(FileTimes::new().set_modified(SystemTime::now() + Duration::from_secs(1)))
            .unwrap();
        drop(file);
        let err = acquire_with(&path, Duration::ZERO, Duration::ZERO, POLL)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Transport(_)), "{err:?}");
    }
}
