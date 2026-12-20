//! Query DXCore once per process. Keep the OpenGL renderer separate from
//! adapters that are installed but idle on hybrid systems.
use std::{ffi::c_void, sync::OnceLock};
use windows::{
    core::{Interface, GUID, HRESULT},
    Win32::Graphics::DXCore::*,
};
use windows_sys::Win32::System::LibraryLoader::*;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Graphics {
    Integrated,
    Dedicated(Option<u64>),
    Software,
    #[default]
    Unknown,
}
#[derive(Debug)]
struct Adapter {
    name: String,
    kind: Graphics,
}
impl Adapter {
    fn description(&self) -> String {
        let model = self
            .name
            .replace("(R)", "")
            .replace("(TM)", "")
            .replace("NVIDIA GeForce ", "")
            .replace(" Graphics", "")
            .replace("/PCIe/SSE2", "");
        let model = if model.chars().count() > 20 {
            format!("{}…", model.chars().take(18).collect::<String>())
        } else {
            model
        };
        let kind = match self.kind {
            Graphics::Integrated => "Integrated · shared".into(),
            Graphics::Dedicated(Some(v)) => format!("Dedicated · {}", capacity(v)),
            Graphics::Dedicated(None) => "Dedicated · VRAM unknown".into(),
            Graphics::Software => "Software".into(),
            Graphics::Unknown => "GPU details unavailable".into(),
        };
        format!("{model} · {kind}")
    }
}
fn capacity(bytes: u64) -> String {
    let mb = bytes as f64 / 1048576.;
    if mb >= 1023. && (mb / 1024. - (mb / 1024.).round()).abs() < 0.01 {
        format!("{:.0} GB", mb / 1024.)
    } else if mb >= 1024. {
        format!("{:.1} GB", mb / 1024.)
    } else {
        format!("{mb:.0} MB")
    }
}

pub struct Inventory {
    pub active: Graphics,
    pub summary: String,
    pub other: Option<String>,
    pub details: String,
}
static INVENTORY: OnceLock<Inventory> = OnceLock::new();

fn normalized(s: &str) -> String {
    s.to_ascii_lowercase()
        .replace("(r)", "")
        .replace("(tm)", "")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}
fn identify(name: &str, list: &[Adapter]) -> Option<usize> {
    let key = normalized(name);
    if key.is_empty() {
        return None;
    }
    if let Some(i) = list.iter().position(|a| normalized(&a.name) == key) {
        return Some(i);
    }
    let mut matches = list.iter().enumerate().filter(|(_, a)| {
        let n = normalized(&a.name);
        n.len() >= 6 && (key.contains(&n) || (key.len() >= 6 && n.contains(&key)))
    });
    if let Some((i, _)) = matches.next() {
        return matches.next().is_none().then_some(i);
    }
    let vendor = ["intel", "nvidia", "amd"]
        .into_iter()
        .find(|s| key.starts_with(s))?;
    let mut same = list
        .iter()
        .enumerate()
        .filter(|(_, a)| normalized(&a.name).starts_with(vendor));
    let (i, _) = same.next()?;
    same.next().is_none().then_some(i)
}
fn inventory(renderer: &str, mut cards: Vec<Adapter>) -> Inventory {
    let lower = renderer.to_ascii_lowercase();
    let software = [
        "llvmpipe",
        "swiftshader",
        "gdi generic",
        "microsoft basic render",
        "softpipe",
    ]
    .iter()
    .any(|n| lower.contains(n));
    let active = if let Some(i) = identify(renderer, &cards).filter(|_| !software) {
        cards.remove(i)
    } else {
        Adapter {
            name: renderer.into(),
            kind: if software {
                Graphics::Software
            } else {
                Graphics::Unknown
            },
        }
    };
    let mut details = format!("Active · {}", active.name);
    for card in std::iter::once(&active).chain(cards.iter()) {
        let info = match card.kind {
            Graphics::Integrated => "Integrated GPU · shared system memory".to_string(),
            Graphics::Dedicated(Some(n)) => format!("Dedicated GPU · {} VRAM", capacity(n)),
            Graphics::Dedicated(None) => "Dedicated GPU · VRAM unknown".to_string(),
            Graphics::Unknown => "Type and VRAM unavailable".to_string(),
            Graphics::Software => "Software renderer".to_string(),
        };
        if !std::ptr::eq(card, &active) {
            details.push_str(&format!("\nAlso detected · {}", card.name));
        }
        details.push_str(&format!("\n{info}"));
    }
    let other = cards
        .iter()
        .max_by_key(|a| match a.kind {
            Graphics::Dedicated(n) => n.unwrap_or(1),
            _ => 0,
        })
        .map(Adapter::description);
    Inventory {
        active: active.kind,
        summary: active.description(),
        other,
        details,
    }
}
pub fn init(gl: Option<&eframe::glow::Context>) -> &'static Inventory {
    use eframe::glow::{HasContext, RENDERER};
    INVENTORY.get_or_init(|| {
        let renderer = gl
            .map(|g| unsafe { g.get_parameter_string(RENDERER) })
            .unwrap_or_else(|| "Unknown".into());
        inventory(&renderer, enumerate().unwrap_or_default())
    })
}
pub fn get() -> Option<&'static Inventory> {
    INVENTORY.get()
}

// Numeric properties have fixed byte widths. Read a byte buffer instead of
// trusting the driver to return a well-formed Rust bool.
fn property(a: &IDXCoreAdapter, key: DXCoreAdapterProperty) -> Option<Vec<u8>> {
    unsafe {
        if !a.IsPropertySupported(key) {
            return None;
        }
        let n = a.GetPropertySize(key).ok()?;
        if !(1..=4096).contains(&n) {
            return None;
        }
        let mut buf = vec![0u8; n];
        a.GetProperty(key, n, buf.as_mut_ptr().cast()).ok()?;
        Some(buf)
    }
}
fn enumerate() -> Option<Vec<Adapter>> {
    // Late binding keeps the executable usable on older systems without DXCore.
    struct Module(windows_sys::Win32::Foundation::HMODULE);
    impl Drop for Module {
        fn drop(&mut self) {
            unsafe {
                windows_sys::Win32::Foundation::FreeLibrary(self.0);
            }
        }
    }
    unsafe {
        let path: Vec<u16> = "dxcore.dll\0".encode_utf16().collect();
        let handle = LoadLibraryExW(
            path.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if handle.is_null() {
            return None;
        }
        let module = Module(handle);
        let addr = GetProcAddress(module.0, c"DXCoreCreateAdapterFactory".as_ptr().cast())?;
        type Create = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;
        let create: Create = std::mem::transmute(addr);
        let mut raw = std::ptr::null_mut();
        create(&IDXCoreAdapterFactory::IID, &mut raw).ok().ok()?;
        if raw.is_null() {
            return None;
        }
        let factory = IDXCoreAdapterFactory::from_raw(raw);
        let list: IDXCoreAdapterList = factory
            .CreateAdapterList(&[DXCORE_ADAPTER_ATTRIBUTE_D3D11_GRAPHICS])
            .ok()?;
        let mut out = vec![];
        for i in 0..list.GetAdapterCount() {
            let Ok(a) = list.GetAdapter::<IDXCoreAdapter>(i) else {
                continue;
            };
            if property(&a, IsHardware).as_deref() != Some(&[1][..]) {
                continue;
            }
            let Some(name) = property(&a, DriverDescription) else {
                continue;
            };
            let name = String::from_utf8_lossy(&name)
                .trim_end_matches('\0')
                .trim()
                .to_string();
            if name.is_empty() {
                continue;
            }
            let kind = match property(&a, IsIntegrated).as_deref() {
                Some([1]) => Graphics::Integrated,
                Some([0]) => Graphics::Dedicated(
                    property(&a, DedicatedAdapterMemory)
                        .and_then(|v| v.try_into().ok())
                        .map(u64::from_ne_bytes),
                ),
                _ => Graphics::Unknown,
            };
            out.push(Adapter { name, kind });
        }
        Some(out)
    }
}
#[test]
fn hybrid() {
    let cards = || {
        vec![
            Adapter {
                name: "NVIDIA GeForce RTX 2050".into(),
                kind: Graphics::Dedicated(Some(4 << 30)),
            },
            Adapter {
                name: "Intel(R) UHD Graphics".into(),
                kind: Graphics::Integrated,
            },
        ]
    };
    let intel = inventory("Intel UHD Graphics", cards());
    assert_eq!(intel.active, Graphics::Integrated);
    assert!(intel.details.contains("4 GB VRAM"));
    assert_eq!(
        inventory("NVIDIA GeForce RTX 2050/PCIe/SSE2", cards()).active,
        Graphics::Dedicated(Some(4 << 30))
    );
    assert_eq!(inventory("llvmpipe", cards()).active, Graphics::Software);
    assert_eq!(inventory("unmatched", cards()).active, Graphics::Unknown);
}
