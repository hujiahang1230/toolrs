//! 同目录原子写：先完成临时文件并同步，再替换目标。
//! Windows 使用 MoveFileExW(REPLACE_EXISTING)，不先删除原文件。

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn temp_path(path: &Path, id: u64) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("设置路径没有文件名: {}", path.display()))?;
    let mut temp_name = OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(".tmp-{}-{id}", std::process::id()));
    Ok(path.with_file_name(temp_name))
}

fn write_temp(path: &Path, contents: &[u8]) -> Result<PathBuf, String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建临时文件目录失败: {e}"))?;
    }
    for _ in 0..100 {
        let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let temp = temp_path(path, id)?;
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(mut file) => {
                let result = file.write_all(contents).and_then(|()| file.sync_all());
                drop(file);
                if let Err(e) = result {
                    let _ = std::fs::remove_file(&temp);
                    return Err(format!("写入临时文件失败: {e}"));
                }
                return Ok(temp);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("创建临时文件失败: {e}")),
        }
    }
    Err("无法分配唯一的临时文件路径".into())
}

/// 将 `contents` 原子替换到 `path`。失败时尽量清理临时文件，并保留原目标。
pub fn write(path: &Path, contents: &[u8]) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("目标路径不能为空".into());
    }
    let temp = write_temp(path, contents)?;

    #[cfg(windows)]
    let result = {
        use crate::platform::windows::ffi;
        use std::os::windows::ffi::OsStrExt;
        let from: Vec<u16> = temp
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let to: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let ok = unsafe {
            ffi::MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                ffi::MOVEFILE_REPLACE_EXISTING | ffi::MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    };

    #[cfg(not(windows))]
    let result = std::fs::rename(&temp, path).map_err(|e| e);

    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&temp);
            Err(format!("替换目标文件失败: {e}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "toolrs-atomic-{tag}-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn replaces_existing_file_without_leaving_temp_files() {
        let dir = test_dir("replace");
        let path = dir.join("prefs.toml");
        write(&path, b"one").unwrap();
        write(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_replacement_preserves_existing_target() {
        let dir = test_dir("failure");
        let target = dir.join("target");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("keep.txt"), b"keep").unwrap();
        assert!(write(&target, b"new").is_err());
        assert_eq!(std::fs::read(target.join("keep.txt")).unwrap(), b"keep");
        assert!(!std::fs::read_dir(&dir).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains(".tmp-")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
