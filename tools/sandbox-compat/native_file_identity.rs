//! R1.8 Windows-only launch-time path identity guard.
//!
//! A local candidate, not an authenticated release or complete loader inventory.
//! Requires owned staging with no hostile pre-existing writable handles. Directory
//! and component handles are held until after the caller returns from launch.
//! Existing SHA-256 verification is performed by the calling production launcher.
use std::{ffi::c_void, fs::{self, File, OpenOptions}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::{Path, PathBuf}};

const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const FILE_READ_ATTRIBUTES: u32 = 0x80;
const FILE_ID_INFO_CLASS: i32 = 18;
const FILE_BASIC_INFO_CLASS: i32 = 0;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct FileIdInfo { volume: u64, id: [u8; 16] }
#[repr(C)]
#[derive(Default)]
struct FileBasicInfo { created: i64, accessed: i64, written: i64, changed: i64, attrs: u32 }

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileInformationByHandleEx(handle: *mut c_void, class: i32, out: *mut c_void, size: u32) -> i32;
    fn GetFinalPathNameByHandleW(handle: *mut c_void, buffer: *mut u16, length: u32, flags: u32) -> u32;
}

fn query<T>(file: &File, class: i32, out: &mut T) -> Result<(), String> {
    let ok = unsafe { GetFileInformationByHandleEx(
        file.as_raw_handle(), class, (out as *mut T).cast(),
        u32::try_from(std::mem::size_of::<T>()).map_err(|e| e.to_string())?
    ) };
    if ok == 0 { Err(format!("GetFileInformationByHandleEx: {}", std::io::Error::last_os_error())) }
    else { Ok(()) }
}

fn final_path(file: &File) -> Result<String, String> {
    let needed = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), std::ptr::null_mut(), 0, 0) };
    if !(1..=32767).contains(&needed) { return Err("unavailable or excessive final path".into()); }
    let mut buffer = vec![0u16; needed as usize + 1];
    let size = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), buffer.as_mut_ptr(), buffer.len() as u32, 0) };
    if size == 0 || size as usize >= buffer.len() { return Err("final path retrieval failed".into()); }
    String::from_utf16(&buffer[..size as usize]).map_err(|_| "non-UTF16 final path".into())
}

fn normalized_expected_path(path: &Path) -> Result<String, String> {
    // Win32 accepts '/' and '\\' as separators, but GetFinalPathNameByHandleW
    // returns only backslashes. This normalizes spelling, not object identity.
    Ok(path.to_str().ok_or("non-Unicode expected path")?.replace('/', "\\"))
}

fn identity(file: &File, path: &Path, directory: bool) -> Result<FileIdInfo, String> {
    let mut basic = FileBasicInfo::default();
    query(file, FILE_BASIC_INFO_CLASS, &mut basic)?;
    if basic.attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("opened reparse point rejected".into());
    }
    if (basic.attrs & FILE_ATTRIBUTE_DIRECTORY != 0) != directory {
        return Err("opened object type mismatch".into());
    }
    let final_name = final_path(file)?;
    let expected = normalized_expected_path(path)?;
    let normalized = final_name.strip_prefix(r"\\?\").ok_or("nonlocal final path")?;
    if normalized.starts_with(r"UNC\") || !normalized.eq_ignore_ascii_case(&expected) {
        return Err("opened final path differs from staging path".into());
    }
    let mut result = FileIdInfo { volume: 0, id: [0;16] };
    query(file, FILE_ID_INFO_CLASS, &mut result)?;
    Ok(result)
}

fn open_directory(path: &Path) -> Result<File, String> {
    OpenOptions::new().read(true)
        .access_mode(FILE_READ_ATTRIBUTES)
        // Ancestors include the drive root. Do not block unrelated host writes
        // merely because an ancestor name is pinned. We intentionally omit
        // FILE_SHARE_DELETE so the pinned name cannot be renamed or removed.
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path).map_err(|e| format!("pin directory {}: {e}", path.display()))
}

fn open_component(path: &Path) -> Result<File, String> {
    // Reopen by name, reject reparse points, and do not share deletion.
    OpenOptions::new().read(true)
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path).map_err(|e| format!("reopen component {}: {e}", path.display()))
}

struct PinnedDirectory { path: PathBuf, file: File, id: FileIdInfo }

/// Must be retained for the entire child lifetime; no implicit permission to launch.
pub(crate) struct PinnedLaunchFiles<'a> {
    root: PathBuf,
    dirs: Vec<PinnedDirectory>,
    worker: &'a File,
    worker_path: PathBuf,
    worker_id: FileIdInfo,
    model: &'a File,
    model_path: PathBuf,
    model_id: FileIdInfo,
}

impl<'a> PinnedLaunchFiles<'a> {
    pub(crate) fn verify(
        root: &Path, worker_path: &Path, model_path: &Path,
        worker: &'a File, model: &'a File,
    ) -> Result<Self, String> {
        if !root.is_absolute() || !worker_path.is_absolute() || !model_path.is_absolute() {
            return Err("relative staging path".into());
        }
        if worker_path != root.join("ro/drm-llama-worker.exe") || model_path != root.join("ro/model.gguf") {
            return Err("unexpected worker/model layout".into());
        }
        let mut paths: Vec<PathBuf> = root.ancestors().map(Path::to_path_buf).collect();
        paths.reverse();
        paths.push(root.join("ro"));
        paths.push(root.join("rw"));
        let mut dirs = Vec::new();
        for path in paths {
            let file = open_directory(&path)?;
            let id = identity(&file, &path, true)?;
            if dirs.iter().any(|d: &PinnedDirectory| d.id == id) {
                return Err("aliased staging directories".into());
            }
            dirs.push(PinnedDirectory { path, file, id });
        }
        // Holding the directory handles before enumerating limits path swapping.
        let mut root_entries = fs::read_dir(root).map_err(|e| e.to_string())?
            .map(|entry| entry.map(|e| e.file_name()).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        root_entries.sort();
        if root_entries != [std::ffi::OsString::from("ro"), std::ffi::OsString::from("rw")] {
            return Err("unexpected staging root entries".into());
        }
        // Deny unreviewed DLLs: a real release needs a separately authenticated DLL inventory.
        let mut names = fs::read_dir(root.join("ro")).map_err(|e| e.to_string())?
            .map(|entry| entry.map(|e| e.file_name()).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        names.sort();
        let mut expected = vec![std::ffi::OsString::from("drm-llama-worker.exe"), std::ffi::OsString::from("model.gguf")];
        expected.sort();
        if names != expected { return Err("unreviewed RO component/DLL inventory".into()); }
        let worker_id = identity(worker, worker_path, false)?;
        let model_id = identity(model, model_path, false)?;
        if worker_id == model_id || dirs.iter().any(|d| d.id == worker_id || d.id == model_id) {
            return Err("aliased worker/model identity".into());
        }
        Ok(Self {
            root: root.into(), dirs, worker, worker_path: worker_path.into(), worker_id,
            model, model_path: model_path.into(), model_id,
        })
    }

    /// Bind an ACL mutation handle to the exact previously pinned object.
    /// Unenumerated RO objects or arbitrary paths are never grant targets.
    pub(crate) fn check_acl_target(&self, path: &Path, handle: &File) -> Result<(), String> {
        let expected = if path == self.worker_path {
            self.worker_id
        } else if path == self.model_path {
            self.model_id
        } else if let Some(directory) = self.dirs.iter().find(|d| d.path == path) {
            directory.id
        } else if path.starts_with(self.dirs.last().ok_or("missing RW pin")?.path.as_path()) {
            // RW children are snapshotted before grant; their identity is then
            // held by NativeAclTransaction, never caller-provided hashes.
            let is_dir = fs::symlink_metadata(path).map_err(|e| e.to_string())?.is_dir();
            return identity(handle, path, is_dir).map(|_| ());
        } else {
            return Err("unreviewed ACL target outside pinned staging".into());
        };
        let is_dir = self.dirs.iter().any(|d| d.path == path);
        if identity(handle, path, is_dir)? != expected {
            return Err("ACL target identity differs from pinned File ID".into());
        }
        Ok(())
    }

    /// Windows directory-handle pinning alone does not freeze child creation.
    /// A newly dropped DLL or renamed entry after initial verification must
    /// invalidate the guard even when the pinned directory File IDs are stable.
    fn verify_names(&self) -> Result<(), String> {
        let root = self.root.as_path();
        let mut entries = fs::read_dir(root).map_err(|e| e.to_string())?
            .map(|entry| entry.map(|e| e.file_name()).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        entries.sort();
        if entries != [std::ffi::OsString::from("ro"), std::ffi::OsString::from("rw")] {
            return Err("staging root inventory changed after pin".into());
        }
        let mut ro_entries = fs::read_dir(root.join("ro")).map_err(|e| e.to_string())?
            .map(|entry| entry.map(|e| e.file_name()).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        ro_entries.sort();
        let mut expected = vec![std::ffi::OsString::from("drm-llama-worker.exe"),
            std::ffi::OsString::from("model.gguf")];
        expected.sort();
        if ro_entries != expected {
            return Err("unreviewed RO component added or removed after pin".into());
        }
        Ok(())
    }

    /// Repeat immediately before spawn; still not a defense against hostile
    /// pre-existing writable handles or replacement after this check.
    pub(crate) fn check(&self) -> Result<(), String> {
        self.verify_names()?;
        for directory in &self.dirs {
            // Retaining a handle does not prove its path still points to it.
            let by_path = open_directory(&directory.path)?;
            if identity(&directory.file, &directory.path, true)? != directory.id
                || identity(&by_path, &directory.path, true)? != directory.id {
                return Err("pinned directory pathname identity changed".into());
            }
        }
        let worker_by_path = open_component(&self.worker_path)?;
        let model_by_path = open_component(&self.model_path)?;
        if identity(self.worker, &self.worker_path, false)? != self.worker_id
            || identity(&worker_by_path, &self.worker_path, false)? != self.worker_id
            || identity(self.model, &self.model_path, false)? != self.model_id
            || identity(&model_by_path, &self.model_path, false)? != self.model_id {
            return Err("pinned component pathname identity changed".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_windows_slashes() {
        let path = Path::new(r"C:\stage/ro\model.gguf");
        assert_eq!(normalized_expected_path(path).unwrap(), r"C:\stage\ro\model.gguf");
    }
}
