use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::core::Interface as _;

use super::super::{HUSH, Sound};
use super::{Outlet, sides};

pub(crate) use windows::core::Result;

const SEARCH: Duration = Duration::from_millis(500);
const HUSHED: Duration = Duration::from_secs(2);
const RECHECK: Duration = Duration::from_secs(5);

const LISTENS: usize = 5;
const LISTEN_GAP: Duration = Duration::from_millis(40);

pub(super) fn outlet(process: u32) -> Option<Outlet> {
    let _apartment = Apartment::enter().ok()?;
    let devices: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
    let sessions = sessions_of(&devices, process).ok()?;
    let open = sessions
        .iter()
        .any(|session| unsafe { session.GetState() }.is_ok_and(|at| at == AudioSessionStateActive));
    let meters: Vec<IAudioMeterInformation> = sessions
        .iter()
        .filter_map(|session| session.cast().ok())
        .collect();
    let sounding = open
        && (0..LISTENS).any(|turn| {
            if turn > 0 {
                std::thread::sleep(LISTEN_GAP);
            }
            meters
                .iter()
                .any(|meter| unsafe { meter.GetPeakValue() }.is_ok_and(|peak| peak > HUSH))
        });
    Some(Outlet { open, sounding })
}

pub(crate) struct Apartment;

impl Apartment {
    pub(crate) fn enter() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct Snapshot(HANDLE);

impl Drop for Snapshot {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) }.ok();
    }
}

struct Session {
    control: IAudioSessionControl2,
    meter: IAudioMeterInformation,
    peaks: Vec<f32>,
}

impl Session {
    fn open(&self) -> bool {
        unsafe { self.control.GetState() }.is_ok_and(|state| state == AudioSessionStateActive)
    }

    fn muted(&self) -> bool {
        self.control
            .cast::<ISimpleAudioVolume>()
            .is_ok_and(|volume| unsafe {
                volume.GetMute().is_ok_and(|mute| mute.as_bool())
                    || volume.GetMasterVolume().is_ok_and(|level| level <= 0.)
            })
    }
}

pub(crate) struct Meters {
    sessions: Vec<Session>,
    process: Option<u32>,
    searched: Option<Instant>,
    sounded: bool,
    devices: IMMDeviceEnumerator,
    _apartment: Apartment,
}

impl Meters {
    pub(crate) fn open() -> Result<Self> {
        let apartment = Apartment::enter()?;
        let devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
        Ok(Self {
            sessions: Vec::new(),
            process: None,
            searched: None,
            sounded: false,
            devices,
            _apartment: apartment,
        })
    }

    pub(super) fn read(&mut self, process: Option<u32>) -> [f32; 2] {
        self.follow(process);
        let Some(process) = process else {
            return [0.; 2];
        };
        let patience = match (self.sessions.is_empty(), self.sounded) {
            (true, _) => SEARCH,
            (false, false) => HUSHED,
            (false, true) => RECHECK,
        };
        self.refresh(process, patience);
        self.loudest()
    }

    pub(crate) fn listen(&mut self, process: u32) -> Option<Sound> {
        self.follow(Some(process));
        let heard = |peaks: [f32; 2]| peaks.iter().any(|side| *side > HUSH);
        if heard(self.loudest()) {
            return Some(Sound::Heard);
        }
        let patience = match self.sessions.is_empty() {
            true => SEARCH,
            false => HUSHED,
        };
        if self.refresh(process, patience) && heard(self.loudest()) {
            return Some(Sound::Heard);
        }
        if self.sessions.is_empty() {
            return None;
        }
        let open: Vec<_> = self
            .sessions
            .iter()
            .filter(|session| session.open())
            .collect();
        match !open.is_empty() && open.into_iter().all(Session::muted) {
            true => Some(Sound::Muted),
            false => Some(Sound::Silent),
        }
    }

    fn follow(&mut self, process: Option<u32>) {
        if self.process != process {
            self.process = process;
            self.sessions.clear();
            self.searched = None;
        }
    }

    fn refresh(&mut self, process: u32, patience: Duration) -> bool {
        let due = self
            .searched
            .is_none_or(|searched| searched.elapsed() >= patience);
        if due {
            self.sessions = self.search(process).unwrap_or_else(|error| {
                log::debug!("spectrum: cannot list the audio sessions: {error}");
                Vec::new()
            });
            self.searched = Some(Instant::now());
        }
        due
    }

    fn loudest(&mut self) -> [f32; 2] {
        let mut loudest = [0f32; 2];
        self.sessions.retain_mut(|session| {
            let read = unsafe { session.meter.GetChannelsPeakValues(&mut session.peaks) };
            if read.is_ok() {
                for (loudest, side) in loudest.iter_mut().zip(sides(&session.peaks)) {
                    *loudest = loudest.max(side);
                }
            }
            read.is_ok()
        });
        self.sounded = loudest.iter().any(|side| *side > HUSH);
        loudest
    }

    fn search(&self, process: u32) -> Result<Vec<Session>> {
        Ok(sessions_of(&self.devices, process)?
            .into_iter()
            .filter_map(|session| {
                let meter = session.cast::<IAudioMeterInformation>().ok()?;
                let channels = unsafe { meter.GetMeteringChannelCount() }.ok()?;
                Some(Session {
                    control: session,
                    meter,
                    peaks: vec![0.; channels as usize],
                })
            })
            .collect())
    }
}

pub(crate) fn sessions_of(
    devices: &IMMDeviceEnumerator,
    process: u32,
) -> Result<Vec<IAudioSessionControl2>> {
    let mut found = Vec::new();
    let endpoints = unsafe { devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }?;
    for index in 0..unsafe { endpoints.GetCount() }? {
        let listed = unsafe {
            endpoints
                .Item(index)
                .and_then(|device| device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                .and_then(|manager| manager.GetSessionEnumerator())
        };
        let Ok(listed) = listed else {
            continue;
        };
        for index in 0..unsafe { listed.GetCount() }.unwrap_or_default() {
            let owned = unsafe { listed.GetSession(index) }
                .and_then(|session| session.cast::<IAudioSessionControl2>())
                .and_then(|session| Ok((unsafe { session.GetProcessId() }?, session)));
            if let Ok((owner, session)) = owned
                && owner != 0
            {
                found.push((owner, session));
            }
        }
    }
    let family = family(process, &running());
    Ok(found
        .into_iter()
        .filter(|(owner, _)| family.contains(owner))
        .map(|(_, session)| session)
        .collect())
}

struct Process {
    id: u32,
    parent: u32,
    program: String,
}

fn family(root: u32, running: &[Process]) -> Vec<u32> {
    let Some(program) = running
        .iter()
        .find(|process| process.id == root)
        .map(|process| &process.program)
    else {
        return Vec::new();
    };
    running
        .iter()
        .filter(|process| {
            process.id == root
                || process.parent == root && process.program.eq_ignore_ascii_case(program)
        })
        .map(|process| process.id)
        .collect()
}

fn running() -> Vec<Process> {
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let snapshot = Snapshot(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut running = Vec::new();
    let mut next = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while next.is_ok() {
        let length = entry
            .szExeFile
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(entry.szExeFile.len());
        running.push(Process {
            id: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
            program: String::from_utf16_lossy(&entry.szExeFile[..length]),
        });
        next = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    running
}

#[cfg(test)]
mod tests {
    use super::super::super::Spectrum;
    use super::*;

    fn process(id: u32, parent: u32, program: &str) -> Process {
        Process {
            id,
            parent,
            program: program.to_owned(),
        }
    }

    #[test]
    fn only_our_program_and_its_own_child_count() {
        let running = [
            process(10, 1, "tafla.exe"),
            process(20, 10, "soloist.exe"),
            process(21, 20, "Soloist.exe"),
            process(22, 20, "helper.exe"),
            process(30, 1, "soloist.exe"),
            process(31, 30, "soloist.exe"),
            process(40, 1, "browser.exe"),
        ];
        assert_eq!(family(20, &running), [20, 21]);
    }

    #[test]
    fn a_program_that_is_gone_leaves_nothing_to_meter() {
        assert!(family(20, &[process(21, 20, "soloist.exe")]).is_empty());
    }

    #[test]
    fn nothing_is_searched_before_the_program_starts() {
        let mut meters = Meters::open().unwrap();
        assert_eq!(meters.read(None), [0.; 2]);
        assert!(meters.searched.is_none());
    }

    #[test]
    fn a_silent_program_reads_as_silence() {
        let mut meters = Meters::open().unwrap();
        assert_eq!(meters.read(Some(std::process::id())), [0.; 2]);
        assert_eq!(meters.listen(std::process::id()), None);
    }

    #[test]
    #[ignore = "reads the meter of a Soloist that is playing"]
    fn a_playing_soloist_moves_the_wave() {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

        fn spent() -> Duration {
            let mut times = [FILETIME::default(); 4];
            let [created, exited, kernel, user] = &mut times;
            unsafe { GetProcessTimes(GetCurrentProcess(), created, exited, kernel, user) }.unwrap();
            let ticks =
                |time: &FILETIME| (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64;
            Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
        }

        let running = running();
        let soloist = running
            .iter()
            .find(|process| {
                process.program.eq_ignore_ascii_case("soloist.exe")
                    && !family(process.parent, &running).contains(&process.id)
            })
            .expect("no soloist is running")
            .id;

        let mut meters = Meters::open().unwrap();
        let started = Instant::now();
        let sessions = meters.search(soloist).unwrap().len();
        let first = started.elapsed();
        let started = Instant::now();
        meters.search(soloist).unwrap();
        let again = started.elapsed();
        meters.read(Some(soloist));
        let started = Instant::now();
        for _ in 0..200 {
            meters.read(Some(soloist));
        }
        println!(
            "pid {soloist}, {sessions} session(s), search {first:?} then {again:?}, read {:?}",
            started.elapsed() / 200
        );
        drop(meters);

        let (spectrum, loudness) = Spectrum::of_loudness(1.);
        spectrum.set_absolute(true);
        loudness.set_process(Some(soloist));
        let idle = spent();
        std::thread::sleep(Duration::from_secs(5));
        println!("cpu over 5 s unheard {:?}", spent() - idle);
        let listening = spectrum.listen();
        let (busy, started) = (spent(), Instant::now());
        let mut middle = Vec::new();
        while started.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(100));
            let (left, right) = (spectrum.left(), spectrum.right());
            middle.push(left[16]);
            println!(
                "{:>6} L {:.2} {:.2} {:.2} {:.2} R {:.2} {:.2} {:.2} {:.2}",
                started.elapsed().as_millis(),
                left[16],
                left[20],
                left[25],
                left[31],
                right[16],
                right[20],
                right[25],
                right[31]
            );
        }
        println!("cpu over 15 s heard {:?}", spent() - busy);
        drop(listening);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(spectrum.left(), vec![0.; 32]);
        let (low, high) = middle.iter().fold((1f32, 0f32), |(low, high), at| {
            (low.min(*at), high.max(*at))
        });
        assert!(high - low > 0.05, "the wave stood still at {low}..{high}");
    }
}
