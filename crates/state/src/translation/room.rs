use std::path::Path;

pub(super) fn free(folder: &Path) -> Option<u64> {
    let standing = folder.ancestors().find(|place| place.is_dir())?;
    measured(standing)
}

#[cfg(windows)]
fn measured(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt as _;

    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let folder = folder
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect::<Vec<_>>();
    let mut free = 0;
    let told = unsafe {
        GetDiskFreeSpaceExW(
            folder.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (told != 0).then_some(free)
}

#[cfg(unix)]
fn measured(folder: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt as _;

    let folder = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut told = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(folder.as_ptr(), told.as_mut_ptr()) } != 0 {
        return None;
    }
    let told = unsafe { told.assume_init() };
    Some((told.f_bavail as f64 * told.f_frsize as f64) as u64)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_not_made_yet_has_the_room_of_the_disk_it_goes_on() {
        let root = tempfile::tempdir().unwrap();
        let free = super::free(&root.path().join("not").join("yet"));
        assert!(free.is_some_and(|free| free > 0));
    }
}
