use super::Hardware;
use eframe::glow::{self, HasContext};
use std::{fs, sync::OnceLock};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Graphics {
    Integrated,
    Dedicated(Option<u64>),
    Software,
    #[default]
    Unknown,
}
pub struct Inventory {
    pub active: Graphics,
    pub summary: String,
    pub details: String,
    pub other: Option<String>,
}
static CARDS: OnceLock<Inventory> = OnceLock::new();
pub fn get() -> Option<&'static Inventory> {
    CARDS.get()
}
pub fn init(gl: Option<&glow::Context>) -> &'static Inventory {
    CARDS.get_or_init(|| {
        let details = gl
            .map(|gl| unsafe { gl.get_parameter_string(glow::RENDERER) })
            .unwrap_or_default();
        let name = details.to_lowercase();
        let active = if ["softpipe", "llvmpipe", "swrast", "software", "swiftshader"]
            .iter()
            .any(|v| name.contains(v))
        {
            Graphics::Software
        } else if name.contains("intel") && !name.contains("arc") {
            Graphics::Integrated
        } else if name.contains("nvidia") {
            // NVX_gpu_memory_info reports dedicated memory in KiB.
            let size = gl
                .filter(|g| g.supported_extensions().contains("GL_NVX_gpu_memory_info"))
                .map(|g| unsafe { g.get_parameter_i32(0x9047) })
                .filter(|n| *n > 0)
                .map(|n| n as u64 * 1024);
            Graphics::Dedicated(size)
        } else if name.contains("radeon") {
            let cards: Vec<_> = fs::read_dir("/sys/class/drm")
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .strip_prefix("card")
                        .is_some_and(|n| n.parse::<usize>().is_ok())
                })
                .map(|e| e.path().join("device"))
                .filter(|d| {
                    fs::read_to_string(d.join("vendor")).is_ok_and(|s| s.trim() == "0x1002")
                })
                .collect();
            let size = if cards.len() == 1 {
                fs::read_to_string(cards[0].join("mem_info_vram_total"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
            } else {
                None
            };
            match size {
                Some(n) if n >= (2 << 30) && name.contains("rx ") => Graphics::Dedicated(Some(n)),
                _ => Graphics::Unknown,
            }
        } else {
            Graphics::Unknown
        };
        let summary = match active {
            Graphics::Dedicated(Some(n)) => {
                format!("Dedicated · {:.1} GiB", n as f64 / 1073741824.)
            }
            Graphics::Software => "Software renderer".into(),
            Graphics::Integrated => "Integrated graphics".into(),
            _ => details.chars().take(36).collect(),
        };
        Inventory {
            active,
            summary,
            details,
            other: None,
        }
    })
}
pub fn hardware() -> Hardware {
    static CPU: OnceLock<Hardware> = OnceLock::new();
    let mut h = *CPU.get_or_init(|| {
        let ram = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("MemTotal:"))?
                    .split_whitespace()
                    .nth(1)?
                    .parse::<u64>()
                    .ok()
            })
            .map(|kb| kb * 1024);
        let info = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let pairs: std::collections::HashSet<_> = info
            .split("\n\n")
            .filter_map(|s| {
                let value = |name: &str| {
                    s.lines()
                        .find(|l| l.starts_with(name))?
                        .split_once(':')
                        .map(|(_, v)| v.trim())
                };
                Some((value("physical id")?, value("core id")?))
            })
            .collect();
        Hardware {
            threads: std::thread::available_parallelism().ok().map(|v| v.get()),
            cores: (!pairs.is_empty()).then_some(pairs.len()),
            ram,
            graphics: Graphics::Unknown,
        }
    });
    if let Some(g) = get() {
        h.graphics = g.active;
    }
    h
}
