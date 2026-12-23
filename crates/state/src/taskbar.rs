#[cfg(windows)]
const WINDOWS_10: u32 = 10_240;
#[cfg(windows)]
const WINDOWS_11: u32 = 22_000;

pub(crate) fn draws_quietly() -> bool {
    #[cfg(windows)]
    {
        build() >= WINDOWS_11
    }
    #[cfg(not(windows))]
    true
}

pub(crate) fn system() -> &'static str {
    #[cfg(windows)]
    match build() {
        WINDOWS_11.. => "win11",
        WINDOWS_10.. => "win10",
        _ => "other",
    }
    #[cfg(not(windows))]
    "other"
}

#[cfg(windows)]
fn build() -> u32 {
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BUILD.get_or_init(read_build)
}

#[cfg(windows)]
fn read_build() -> u32 {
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
    let status = unsafe { RtlGetVersion(&mut version) };
    match status {
        0 => version.build,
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
