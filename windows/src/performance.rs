//! Shared by Setup and the viewer. Keep the numeric IDs of saved profiles stable.
#[cfg_attr(windows, path = "gpu.rs")]
#[cfg_attr(target_os = "linux", path = "../../linux/src/gpu.rs")]
pub mod gpu;
use gpu::Graphics;
#[cfg(windows)]
use windows_sys::Win32::System::SystemInformation::*;

pub const AUTO: usize = 0;
pub const FULL: usize = 1;
pub const LITE: usize = 2;
pub const ECO: usize = 3;
pub const MODES: [&str; 4] = ["Auto", "Full", "Lite", "Eco"];

#[derive(Default, Clone, Copy)]
pub struct Hardware {
    pub threads: Option<usize>,
    pub cores: Option<usize>,
    pub ram: Option<u64>,
    pub graphics: Graphics,
}

impl Hardware {
    pub fn recommended(self) -> usize {
        let gib = 1_u64 << 30;
        let cpu = self.cpu_mode();
        // Allow a small amount of driver-reserved memory on 1 and 2 GiB cards.
        let gpu = match self.graphics {
            Graphics::Software => ECO,
            Graphics::Dedicated(Some(n)) if n < gib - (16 << 20) => ECO,
            Graphics::Dedicated(Some(n)) if n >= 2 * gib - (16 << 20) => FULL,
            Graphics::Integrated | Graphics::Dedicated(_) | Graphics::Unknown => LITE,
        };
        // Profile IDs increase as rendering cost decreases.
        cpu.max(gpu)
    }
    pub fn cpu_mode(self) -> usize {
        let gib = 1_u64 << 30;
        if self.cores.is_some_and(|n| n <= 2)
            || self.threads.is_some_and(|n| n <= 2)
            || self.ram.is_some_and(|n| n <= 4 * gib)
        {
            ECO
        } else if self.threads.is_some_and(|n| n <= 4) || self.ram.is_some_and(|n| n <= 8 * gib) {
            LITE
        } else {
            FULL
        }
    }
}

#[cfg(windows)]
fn physical_cores() -> Option<usize> {
    unsafe {
        let mut bytes = 0;
        GetLogicalProcessorInformation(std::ptr::null_mut(), &mut bytes);
        let size = std::mem::size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
        if bytes == 0 || bytes as usize % size != 0 {
            return None;
        }
        let mut entries: Vec<SYSTEM_LOGICAL_PROCESSOR_INFORMATION> =
            vec![std::mem::zeroed(); bytes as usize / size];
        if GetLogicalProcessorInformation(entries.as_mut_ptr(), &mut bytes) == 0 {
            return None;
        }
        let n = entries
            .iter()
            .take(bytes as usize / size)
            .filter(|e| e.Relationship == RelationProcessorCore)
            .count();
        (n > 0).then_some(n)
    }
}

#[cfg(target_os="linux")]
pub fn hardware() -> Hardware {
    gpu::hardware()
}
#[cfg(windows)]
pub fn hardware() -> Hardware {
    static INFO: std::sync::OnceLock<Hardware> = std::sync::OnceLock::new();
    let mut hw = *INFO.get_or_init(|| {
        let ram = unsafe {
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as _;
            (GlobalMemoryStatusEx(&mut m) != 0).then_some(m.ullTotalPhys)
        };
        Hardware {
            threads: std::thread::available_parallelism().ok().map(|n| n.get()),
            graphics: Graphics::Unknown,
            cores: physical_cores(),
            ram,
        }
    });
    if let Some(info) = gpu::get() {
        hw.graphics = info.active;
    }
    hw
}

#[test]
fn hardware_selection() {
    let mode = |cores, threads, gb| {
        Hardware {
            graphics: Graphics::Dedicated(Some(4 << 30)),
            cores: Some(cores),
            threads: Some(threads),
            ram: Some(gb << 30),
        }
        .recommended()
    };
    assert_eq!(mode(2, 4, 4u64), ECO);
    assert_eq!(mode(6, 12, 4u64), ECO);
    assert_eq!(mode(2, 4, 16u64), ECO);
    assert_eq!(mode(4, 4, 16u64), LITE);
    assert_eq!(mode(6, 12, 8u64), LITE);
    assert_eq!(mode(6, 12, 16u64), FULL);
    assert_eq!(Hardware::default().recommended(), LITE);
    let mode = |graphics| {
        Hardware {
            graphics,
            ram: Some(16 << 30),
            cores: Some(6),
            threads: Some(12),
        }
        .recommended()
    };
    assert_eq!(mode(Graphics::Integrated), LITE);
    assert_eq!(mode(Graphics::Dedicated(Some(512 << 20))), ECO);
    assert_eq!(mode(Graphics::Dedicated(Some(1 << 30))), LITE);
    assert_eq!(mode(Graphics::Dedicated(Some(2047 << 20))), FULL);
    assert_eq!(mode(Graphics::Dedicated(None)), LITE);
    assert_eq!(mode(Graphics::Software), ECO);
}
