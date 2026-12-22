//! What the taskbar of the running system does with a progress value.

/// The first build of Windows 11.
#[cfg(windows)]
const WINDOWS_11: u32 = 22_000;

/// Whether progress on the taskbar button is a quiet line, as Windows 11 draws it, so it can be
/// on without being asked for. Windows 10 floods the whole button with green instead. The answer
/// is read once and holds everywhere else.
pub(crate) fn draws_quietly() -> bool {
    #[cfg(windows)]
    {
        static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        *BUILD.get_or_init(build) >= WINDOWS_11
    }
    #[cfg(not(windows))]
    true
}

/// The build number of the running Windows. `RtlGetVersion` tells the real one, where the older
/// calls answer with whatever the executable's manifest claims to support.
#[cfg(windows)]
fn build() -> u32 {
    /// `RTL_OSVERSIONINFOW`, as `winnt.h` lays it out.
    #[repr(C)]
    struct Version {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(version: *mut Version) -> i32;
    }

    let mut version = Version {
        size: size_of::<Version>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    // SAFETY: `version` is a live, writable structure of the layout the call expects, with its
    // size filled in as the call requires.
    let status = unsafe { RtlGetVersion(&mut version) };
    match status {
        0 => version.build,
        // unknown, so progress keeps the default it always had
        _ => WINDOWS_11,
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn the_running_windows_names_a_real_build() {
        assert!(super::build() > 10_000);
    }
}
