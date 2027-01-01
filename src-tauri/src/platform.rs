use crate::model::*;
use std::{fs, io::Write, path::Path};

pub(crate) fn regular_file_exists(path: &Path) -> Result<bool> {
    check_ancestors(path)?;
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(AppError::new("io", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::new("io", "missing parent"))?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".mrenamer-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if replace {
            replace_file(&temporary, path)?;
        } else {
            rename_no_replace(&temporary, path)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(not(windows))]
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    // Replacement is only used for application-owned data files.
    fs::rename(from, to)
}

#[cfg(windows)]
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

pub fn is_link_metadata(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.file_type().is_symlink()
    }
}

pub fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| is_link_metadata(&m))
}

#[derive(Default)]
pub(crate) struct AncestorChecker(std::collections::HashMap<std::path::PathBuf, bool>);

impl AncestorChecker {
    pub(crate) fn check_parents(&mut self, path: &Path) -> Result<()> {
        let Some(parent) = path.parent() else {
            return Ok(());
        };
        let mut pending = Vec::new();
        let mut current = Some(parent);
        while let Some(dir) = current {
            if self.0.contains_key(dir) {
                break;
            }
            pending.push(dir.to_path_buf());
            current = dir.parent();
        }
        let mut safe = current.is_none_or(|dir| self.0[dir]);
        for dir in pending.into_iter().rev() {
            if safe && is_link(&dir) {
                safe = false;
            }
            self.0.insert(dir, safe);
        }
        if safe {
            Ok(())
        } else {
            Err(AppError::new("unsupportedLink", path.display()))
        }
    }
}
pub fn check_ancestors(path: &Path) -> Result<()> {
    if path.ancestors().any(is_link) {
        return Err(AppError::new("unsupportedLink", path.display()));
    }
    Ok(())
}
pub fn rename_no_replace(from: &Path, to: &Path) -> Result<()> {
    check_ancestors(from)?;
    check_ancestors(
        to.parent()
            .ok_or_else(|| AppError::new("invalidName", "parent"))?,
    )?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let a: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
        let b: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
        // Flags 0 intentionally excludes MOVEFILE_REPLACE_EXISTING.
        if unsafe {
            windows_sys::Win32::Storage::FileSystem::MoveFileExW(a.as_ptr(), b.as_ptr(), 0)
        } == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    #[cfg(target_os = "linux")]
    {
        rustix::fs::renameat_with(
            rustix::fs::CWD,
            from,
            rustix::fs::CWD,
            to,
            rustix::fs::RenameFlags::NOREPLACE,
        )
        .map_err(std::io::Error::from)?;
    }
    #[cfg(target_os = "macos")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let a = CString::new(from.as_os_str().as_bytes())
            .map_err(|e| AppError::new("invalidName", e))?;
        let b =
            CString::new(to.as_os_str().as_bytes()).map_err(|e| AppError::new("invalidName", e))?;
        if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    return Err(AppError::new("unsupportedPlatform", "rename"));
    Ok(())
}

pub(crate) const ATOMIC_EXCHANGE: bool = cfg!(any(target_os = "linux", target_os = "macos"));

pub fn supports_exchange(parent: &Path) -> bool {
    if !ATOMIC_EXCHANGE {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        #[repr(C)]
        struct VolumeInfo {
            length: u32,
            capabilities: libc::vol_capabilities_attr_t,
        }
        if let Ok(path) = CString::new(parent.as_os_str().as_bytes()) {
            let mut attributes: libc::attrlist = unsafe { std::mem::zeroed() };
            attributes.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
            attributes.volattr = libc::ATTR_VOL_CAPABILITIES | libc::ATTR_VOL_INFO;
            let mut info: VolumeInfo = unsafe { std::mem::zeroed() };
            if unsafe {
                libc::getattrlist(
                    path.as_ptr(),
                    (&mut attributes as *mut libc::attrlist).cast(),
                    (&mut info as *mut VolumeInfo).cast(),
                    std::mem::size_of_val(&info),
                    0,
                )
            } == 0
            {
                let mask = libc::VOL_CAP_INT_RENAME_SWAP;
                if info.capabilities.valid[libc::VOL_CAPABILITIES_INTERFACES] & mask != 0 {
                    return info.capabilities.capabilities[libc::VOL_CAPABILITIES_INTERFACES]
                        & mask
                        != 0;
                }
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = parent;
    ATOMIC_EXCHANGE
}

pub(crate) fn exchange(from: &Path, to: &Path) -> Result<()> {
    check_ancestors(from)?;
    check_ancestors(to)?;
    #[cfg(target_os = "linux")]
    rustix::fs::renameat_with(
        rustix::fs::CWD,
        from,
        rustix::fs::CWD,
        to,
        rustix::fs::RenameFlags::EXCHANGE,
    )
    .map_err(|errno| match errno {
        rustix::io::Errno::INVAL
        | rustix::io::Errno::NOSYS
        | rustix::io::Errno::NOTSUP
        | rustix::io::Errno::OPNOTSUPP => AppError::new("atomicRenameUnavailable", from.display()),
        _ => std::io::Error::from(errno).into(),
    })?;
    #[cfg(target_os = "macos")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let from_c = CString::new(from.as_os_str().as_bytes())
            .map_err(|error| AppError::new("invalidName", error))?;
        let to_c = CString::new(to.as_os_str().as_bytes())
            .map_err(|error| AppError::new("invalidName", error))?;
        if unsafe { libc::renamex_np(from_c.as_ptr(), to_c.as_ptr(), libc::RENAME_SWAP) } != 0 {
            let error = std::io::Error::last_os_error();
            return Err(match error.raw_os_error() {
                Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP | libc::EOPNOTSUPP) => {
                    AppError::new("atomicRenameUnavailable", from.display())
                }
                _ => error.into(),
            });
        }
    }
    if !ATOMIC_EXCHANGE {
        return Err(AppError::new("atomicRenameUnavailable", from.display()));
    }
    Ok(())
}

pub(crate) fn has_exact_name(path: &Path) -> Result<bool> {
    let (parent, name) = path
        .parent()
        .zip(path.file_name())
        .ok_or_else(|| AppError::new("invalidName", path.display()))?;
    for entry in fs::read_dir(parent)? {
        if entry?.file_name() == name {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) struct RenameIdentity {
    #[cfg(windows)]
    file: Option<fs::File>,
}

impl RenameIdentity {
    pub(crate) fn pin(_path: &Path, _identity: &str) -> Result<Self> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;

            // FAT and exFAT can reassign the directory-entry based ID during a rename.
            // Hold the same handle across the move so the new ID is independently verifiable.
            let file = if _identity.starts_with("LowRes {") {
                let file = fs::OpenOptions::new()
                    .access_mode(0)
                    .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                    .open(_path)?;
                if low_resolution_identity(&file)? != _identity {
                    return Err(AppError::new("stalePlan", _path.display()));
                }
                Some(file)
            } else {
                None
            };
            Ok(Self { file })
        }
        #[cfg(not(windows))]
        Ok(Self {})
    }

    pub(crate) fn identity_at(&self, _path: &Path, _before: &str) -> Result<Option<String>> {
        #[cfg(windows)]
        if let Some(file) = &self.file {
            let identity = low_resolution_identity(file)?;
            check_ancestors(_path)?;
            if fingerprint(_path)?.identity != identity {
                return Err(AppError::new("stalePlan", _path.display()));
            }
            return Ok((identity != _before).then_some(identity));
        }
        Ok(None)
    }
}

#[cfg(windows)]
fn low_resolution_identity(file: &fs::File) -> Result<String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };

    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    let id = file_id::FileId::new_low_res(info.dwVolumeSerialNumber, index);
    Ok(format!("{id:?}"))
}

pub fn valid_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return false;
    }
    #[cfg(windows)]
    {
        if name.ends_with([' ', '.'])
            || name.chars().any(|c| c < ' ' || "<>:\"\\|?*".contains(c))
            || name.encode_utf16().count() > 255
        {
            return false;
        }
        let base = name
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_uppercase();
        if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&base.as_str())
            || (base.starts_with("COM") || base.starts_with("LPT"))
                && ["1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³"]
                    .contains(&&base[3..])
        {
            return false;
        }
    }
    #[cfg(not(windows))]
    if name.len() > 255 {
        return false;
    }
    true
}

pub fn case_sensitivity(parent: &Path) -> Option<bool> {
    #[cfg(windows)]
    {
        use std::{
            fs::OpenOptions,
            os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        };
        use windows_sys::Win32::Storage::FileSystem::{
            FileCaseSensitiveInfo, GetFileInformationByHandleEx, FILE_CASE_SENSITIVE_INFO,
            FILE_FLAG_BACKUP_SEMANTICS,
        };
        let directory = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(parent)
            .ok()?;
        let mut info = FILE_CASE_SENSITIVE_INFO { Flags: 0 };
        if unsafe {
            GetFileInformationByHandleEx(
                directory.as_raw_handle(),
                FileCaseSensitiveInfo,
                (&mut info as *mut FILE_CASE_SENSITIVE_INFO).cast(),
                std::mem::size_of_val(&info) as u32,
            )
        } != 0
        {
            return Some(info.Flags & 1 != 0);
        }
    }
    #[cfg(target_os = "macos")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        #[repr(C)]
        struct VolumeInfo {
            length: u32,
            capabilities: libc::vol_capabilities_attr_t,
        }
        let path = CString::new(parent.as_os_str().as_bytes()).ok()?;
        let mut attributes: libc::attrlist = unsafe { std::mem::zeroed() };
        attributes.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
        attributes.volattr = libc::ATTR_VOL_CAPABILITIES | libc::ATTR_VOL_INFO;
        let mut info: VolumeInfo = unsafe { std::mem::zeroed() };
        if unsafe {
            libc::getattrlist(
                path.as_ptr(),
                (&mut attributes as *mut libc::attrlist).cast(),
                (&mut info as *mut VolumeInfo).cast(),
                std::mem::size_of_val(&info),
                0,
            )
        } == 0
        {
            let mask = libc::VOL_CAP_FMT_CASE_SENSITIVE;
            if info.capabilities.valid[libc::VOL_CAPABILITIES_FORMAT] & mask != 0 {
                return Some(
                    info.capabilities.capabilities[libc::VOL_CAPABILITIES_FORMAT] & mask != 0,
                );
            }
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = parent;
    None
}
