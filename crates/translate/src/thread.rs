#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    Normal,
    Low,
}

impl Priority {
    pub fn apply(self) {
        if self == Self::Low {
            lower();
        }
    }
}

#[cfg(windows)]
fn lower() {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST,
    };
    _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
}

#[cfg(target_os = "linux")]
fn lower() {
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) };
}

#[cfg(target_os = "macos")]
fn lower() {
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0) };
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn lower() {}
