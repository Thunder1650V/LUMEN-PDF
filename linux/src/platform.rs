//! Linux user data, atomic saves and recovery. Never write an unencrypted recovery file.
use crate::pdf::R;
pub use crate::printer::{print, verify_print};
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
};

pub fn root() -> PathBuf {
    let dir = env::var_os("LUMEN_RUST_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .filter(|d| d.is_absolute())
                .unwrap_or_else(|| {
                    PathBuf::from(env::var_os("HOME").expect("HOME is required"))
                        .join(".local/share")
                })
                .join("lumen-pdf")
        });
    let _ = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir);
    dir
}
fn location(p: &Path) -> PathBuf {
    let digest = ring::digest::digest(&ring::digest::SHA256, p.as_os_str().as_encoded_bytes());
    let name: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    root().join(format!("{name}.recovery"))
}
pub fn has_recovery(p: &Path) -> bool {
    location(p).is_file()
}
pub fn clear(p: &Path) {
    let _ = fs::remove_file(location(p));
}
static KEY: OnceLock<R<aead::LessSafeKey>> = OnceLock::new();
use std::sync::atomic::{AtomicU8, Ordering};
static WARNING: AtomicU8 = AtomicU8::new(0);
pub fn warn_recovery() {
    let _ = WARNING.compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
}
pub fn take_recovery_warning() -> bool {
    WARNING
        .compare_exchange(1, 2, Ordering::Relaxed, Ordering::Relaxed)
        .is_ok()
}
pub fn recovery_unavailable() -> bool {
    matches!(KEY.get(), Some(Err(_)))
}
const LOCKED: &str = "Recovery unavailable. Unlock your desktop keyring and install secret-tool.";
fn key() -> R<&'static aead::LessSafeKey> {
    KEY.get_or_init(|| {
        let k = if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--verify")) {
            // Verification only exercises an isolated, single-process round trip.
            let mut k = [0; 32];
            SystemRandom::new().fill(&mut k).map_err(|_| LOCKED)?;
            k
        } else {
            keyring()?
        };
        Ok(aead::LessSafeKey::new(
            aead::UnboundKey::new(&aead::AES_256_GCM, &k).map_err(|_| LOCKED)?,
        ))
    })
    .as_ref()
    .map_err(Clone::clone)
}
fn keyring() -> R<[u8; 32]> {
    // Never start a new D-Bus session or hold the document worker indefinitely.
    if env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none()
        && !env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| Path::new(&d).join("bus").exists())
    {
        return Err(LOCKED.into());
    }
    let tool = || {
        let mut cmd = Command::new("/usr/bin/timeout");
        cmd.args(["--kill-after=1s", "4s", "/usr/bin/secret-tool"]);
        cmd
    };
    let attrs = [
        "application",
        "io.github.Thunder1650V.LumenPDF",
        "purpose",
        "recovery-v1",
    ];
    let guard = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root().join(".key.lock"))
        .map_err(|_| LOCKED)?;
    guard.try_lock().map_err(|_| LOCKED)?;
    let lookup = || {
        tool()
            .arg("lookup")
            .args(attrs)
            .stdin(Stdio::null())
            .output()
            .map_err(|_| LOCKED)
    };
    let mut result = lookup()?;
    if !result.status.success() {
        // Never replace a key on a transient keyring error or while old snapshots exist.
        let marker = root().join(".key-created");
        if result.status.code() != Some(1)
            || marker.exists()
            || !result.stderr.is_empty()
            || fs::read_dir(root())
                .map_err(|_| LOCKED)?
                .flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "recovery"))
        {
            return Err(LOCKED.into());
        }
        let mut raw = [0; 32];
        SystemRandom::new().fill(&mut raw).map_err(|_| LOCKED)?;
        let value: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let mut child = tool()
            .args(["store", "--label=LUMEN PDF recovery"])
            .args(attrs)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|_| LOCKED)?;
        child
            .stdin
            .take()
            .ok_or(LOCKED)?
            .write_all(value.as_bytes())
            .map_err(|_| LOCKED)?;
        if !child.wait().map_err(|_| LOCKED)?.success() {
            return Err(LOCKED.into());
        }
        result = lookup()?;
        if !result.status.success() || result.stdout.trim_ascii() != value.as_bytes() {
            return Err(LOCKED.into());
        }
        fs::write(marker, []).map_err(|_| LOCKED)?;
    }
    let hex = result.stdout.trim_ascii();
    if hex.len() != 64 || !hex.iter().all(u8::is_ascii_hexdigit) {
        return Err(LOCKED.into());
    }
    let mut k = [0; 32];
    for (v, pair) in k.iter_mut().zip(hex.chunks_exact(2)) {
        *v = u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).map_err(|_| LOCKED)?;
    }
    Ok(k)
}
pub fn snapshot(p: &Path, data: &[u8]) -> R<()> {
    let key = key()?;
    let mut iv = [0; 12];
    SystemRandom::new().fill(&mut iv).map_err(|_| LOCKED)?;
    let mut out = Vec::with_capacity(12 + data.len() + 16);
    out.extend_from_slice(&iv);
    out.extend_from_slice(data);
    let tag = key
        .seal_in_place_separate_tag(
            aead::Nonce::assume_unique_for_key(iv),
            aead::Aad::from(p.as_os_str().as_encoded_bytes()),
            &mut out[12..],
        )
        .map_err(|_| LOCKED)?;
    out.extend_from_slice(tag.as_ref());
    atomic(&location(p), &out, false)
}
pub fn recover(p: &Path) -> R<Vec<u8>> {
    let mut data = fs::read(location(p)).map_err(|e| e.to_string())?;
    let (iv, body) = data
        .split_at_mut_checked(12)
        .ok_or("Incomplete recovery data")?;
    let nonce = aead::Nonce::try_assume_unique_for_key(iv).map_err(|_| LOCKED)?;
    key()?
        .open_in_place(
            nonce,
            aead::Aad::from(p.as_os_str().as_encoded_bytes()),
            body,
        )
        .map(|bytes| bytes.to_vec())
        .map_err(|_| "Unable to authenticate recovery file".into())
}
pub fn atomic(path: &Path, data: &[u8], backup: bool) -> R<()> {
    fn save(path: &Path, data: &[u8], backup: bool) -> std::io::Result<()> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(data)?;
        match fs::symlink_metadata(path) {
            Ok(meta) => {
                if !meta.is_file() || meta.permissions().readonly() {
                    return Err(std::io::Error::other(
                        "Choose Save as for a link or read-only file.",
                    ));
                }
                fs::OpenOptions::new()
                    .write(true)
                    .truncate(false)
                    .open(path)?;
                if backup {
                    let mut name = path.as_os_str().to_owned();
                    name.push(".bak");
                    let mut copy = tempfile::NamedTempFile::new_in(dir)?;
                    std::io::copy(&mut fs::File::open(path)?, &mut copy)?;
                    copy.as_file().sync_all()?;
                    copy.persist(name)?;
                }
                tmp.as_file().set_permissions(fs::Permissions::from_mode(
                    meta.permissions().mode() & 0o777,
                ))?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        fs::File::open(dir)?.sync_all()
    }
    save(path, data, backup).map_err(|e| e.to_string())
}
pub fn pdf_date() -> R<String> {
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    if unsafe { libc::gmtime_r(&now, &mut t) }.is_null() {
        return Err("Cannot read date".into());
    }
    Ok(format!(
        "D:{:04}{:02}{:02}{:02}{:02}{:02}Z",
        1900 + t.tm_year,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec
    ))
}
pub fn appearance(_: isize, _: usize, _: bool) -> bool {
    false
}
pub fn initial_size() -> [f32; 2] {
    [1120., 720.]
}
pub fn dark() -> bool {
    env::var("GTK_THEME").is_ok_and(|s| s.to_lowercase().contains("dark"))
}
pub fn reduce_motion() -> bool {
    env::var_os("REDUCE_MOTION").is_some_and(|x| x == "1")
        || Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .is_ok_and(|o| o.stdout.trim_ascii() == b"false")
}
#[test]
fn safe_replacement() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("lecture β.pdf");
    atomic(&p, b"one", false).unwrap();
    atomic(&p, b"two", true).unwrap();
    assert_eq!(fs::read(p.with_extension("pdf.bak")).unwrap(), b"one");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o400)).unwrap();
    assert!(atomic(&p, b"three", false).is_err());
    assert_eq!(fs::read(&p).unwrap(), b"two");
}
