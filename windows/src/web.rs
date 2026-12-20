//! HTTP(S) only. A separate worker streams into a new local file. The UI
//! commits the file on success, so cancel/error paths never open partial data.
use eframe::egui::Context;
use std::{

    fs,
    io::Write,
    path::{Path, PathBuf},

    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc::{self, Receiver},
        Arc,
    },
    time::{Duration, Instant},
};
use url::Url;
#[cfg(windows)]
use std::{fs::File,ffi::c_void,ptr::{null,null_mut}};
#[cfg(windows)]
use windows_sys::Win32::Networking::WinHttp::*;
type Result<T> = std::result::Result<T, String>;
const LIMIT: u64 = 100 * 1024 * 1024;

pub fn address(raw: &str) -> Result<Url> {
    let s = raw.trim();
    if s.len() > 8192
        || s.contains('\\')
        || s.chars().any(char::is_control)
        || !s
            .get(..7)
            .is_some_and(|v| v.eq_ignore_ascii_case("http://"))
            && !s
                .get(..8)
                .is_some_and(|v| v.eq_ignore_ascii_case("https://"))
    {
        return Err("Use a full http:// or https:// address.".into());
    }
    let url = Url::parse(s).map_err(|_| "Check the website address.")?;
    if !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default().is_none_or(|v| v == 0)
        || url.as_str().len() > 8192
    {
        return Err("Use a web address without embedded login details.".into());
    }
    Ok(url)
}

#[cfg(windows)]
struct Handle(*mut c_void);
#[cfg(windows)]
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            Err(network_error())
        } else {
            Ok(Self(raw))
        }
    }
    fn header(&self, key: u32) -> Option<String> {
        let mut buf = vec![0u16; 8193];
        let mut len = (buf.len() * 2) as u32;
        unsafe {
            if WinHttpQueryHeaders(
                self.0,
                key,
                null(),
                buf.as_mut_ptr().cast(),
                &mut len,
                null_mut(),
            ) == 0
            {
                return None;
            }
        }
        String::from_utf16(&buf[..len as usize / 2]).ok()
    }
}
#[cfg(windows)]
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[cfg(windows)]
fn network_error() -> String {
    format!(
        "Could not download the PDF. Check your connection and the URL. ({})",
        std::io::Error::last_os_error()
    )
}
#[cfg(windows)]
fn check(ok: i32) -> Result<()> {
    if ok != 0 {
        Ok(())
    } else {
        Err(network_error())
    }
}

#[derive(Default)]
struct Progress {
    stop: AtomicBool,
    bytes: AtomicU64,
    total: AtomicU64,
}
struct Pending(PathBuf, String);
impl Drop for Pending {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
impl Pending {
    #[cfg(target_os = "linux")]
    fn save(self) -> Result<PathBuf> {
        // Hard-link in the same folder, then Pending::drop unlinks the part file.
        for i in 1..=1000 {
            let suffix = if i == 1 { String::new() } else { format!(" ({i})") };
            let dest = self.0.with_file_name(format!("{}{suffix}.pdf", self.1));
            match fs::hard_link(&self.0, &dest) {
                Ok(()) => return Ok(dest),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
        Err("Too many local copies of this document.".into())
    }
    #[cfg(windows)]
    fn save(self) -> Result<PathBuf> {
        // MoveFileW never replaces an existing document, including if a
        // second instance finishes a download at the same time.
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::MoveFileW;
        let path = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let src = path(&self.0);
        for i in 1..=1000 {
            let suffix = if i == 1 {
                String::new()
            } else {
                format!(" ({i})")
            };
            let dest = self.0.with_file_name(format!("{}{suffix}.pdf", self.1));
            if unsafe { MoveFileW(src.as_ptr(), path(&dest).as_ptr()) } != 0 {
                return Ok(dest);
            }
            let e = std::io::Error::last_os_error();
            if e.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(format!("Could not save the downloaded file. {e}"));
            }
        }
        Err("Too many local copies of this document.".into())
    }
}
pub struct Transfer {
    rx: Receiver<Result<Pending>>,
    progress: Arc<Progress>,
}
impl Drop for Transfer {
    fn drop(&mut self) {
        self.progress.stop.store(true, Relaxed);
    }
}
impl Transfer {
    pub fn start(ctx: Context, url: Url) -> Self {
        let dir = crate::platform::root().join("Web PDFs");
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(Progress::default());
        let p = progress.clone();
        std::thread::spawn(move || {
            let _ = tx.send(download(url, &dir, &p));
            ctx.request_repaint();
        });
        Self { rx, progress }
    }
    pub fn poll(&self) -> Option<Result<PathBuf>> {
        match self.rx.try_recv() {
            Ok(result) => Some(result.and_then(Pending::save)),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err("The download stopped unexpectedly.".into())),
        }
    }
    pub fn progress(&self) -> (u64, u64) {
        (
            self.progress.bytes.load(Relaxed),
            self.progress.total.load(Relaxed),
        )
    }
}
#[cfg(windows)]
fn download(mut url: Url, dir: &Path, p: &Progress) -> Result<Pending> {
    let start = Instant::now();
    let running = || {
        if p.stop.load(Relaxed) {
            Err("Download cancelled.")
        } else if start.elapsed() > Duration::from_secs(120) {
            Err("The download timed out.")
        } else {
            Ok(())
        }
    };
    let too_big = "This file exceeds the 100 MiB download limit.";
    let invalid = "This address did not return a PDF. Try a direct PDF link.";
    unsafe {
        let session = Handle::new(WinHttpOpen(
            wide("LumenPDF/1.0").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(session.0, 8000, 10000, 10000, 15000))?;
        for _ in 0..=5 {
            running()?;
            let host = url.host_str().ok_or("Missing website name.")?;
            let conn = Handle::new(WinHttpConnect(
                session.0,
                wide(host).as_ptr(),
                url.port_or_known_default().ok_or("Missing port.")?,
                0,
            ))?;
            let path = &url[url::Position::BeforePath..url::Position::AfterQuery];
            let flags = if url.scheme() == "https" {
                WINHTTP_FLAG_SECURE
            } else {
                0
            };
            let req = Handle::new(WinHttpOpenRequest(
                conn.0,
                null(),
                wide(path).as_ptr(),
                null(),
                null(),
                null(),
                flags | WINHTTP_FLAG_ESCAPE_DISABLE,
            ))?;
            let disabled = WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_AUTHENTICATION
                | WINHTTP_DISABLE_REDIRECTS;
            check(WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&disabled as *const u32).cast(),
                4,
            ))?;
            check(WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0))?;
            check(WinHttpReceiveResponse(req.0, null_mut()))?;
            let status = req
                .header(WINHTTP_QUERY_STATUS_CODE)
                .ok_or("No response from this website.")?;
            match status.as_str() {
                "301" | "302" | "303" | "307" | "308" => {
                    let target = req
                        .header(WINHTTP_QUERY_LOCATION)
                        .ok_or("Missing redirect address.")?;
                    let next = url.join(&target).map_err(|_| "Invalid redirect address.")?;
                    let next = address(next.as_str())?;
                    if url.scheme() == "https" && next.scheme() != "https" {
                        return Err(
                            "The website tried to redirect to an insecure connection.".into()
                        );
                    }
                    url = next;
                    continue;
                }
                "200" => {}
                _ => {
                    return Err(format!(
                    "The website returned HTTP {status}. Check the link and access permissions."
                ))
                }
            }
            let expected = req
                .header(WINHTTP_QUERY_CONTENT_LENGTH)
                .and_then(|v| v.parse::<u64>().ok());
            if expected.is_some_and(|n| n > LIMIT) {
                return Err(too_big.into());
            }
            p.total.store(expected.unwrap_or_default(), Relaxed);
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let base = url
                .path_segments()
                .and_then(|mut s| s.next_back())
                .unwrap_or_default();
            let base = base
                .strip_suffix(".pdf")
                .or_else(|| base.strip_suffix(".PDF"))
                .unwrap_or(base);
            let clean = base
                .chars()
                .filter(|c| c.is_alphanumeric() || "-_".contains(*c))
                .take(54)
                .collect::<String>();
            let upper = clean.to_ascii_uppercase();
            let label = if clean.is_empty()
                || matches!(upper.as_str(), "COM" | "AUX" | "PRN" | "CON" | "NUL")
                || (upper.starts_with("COM") || upper.starts_with("LPT"))
                    && upper.chars().count() == 4
            {
                "Web PDF".to_owned()
            } else {
                clean
            };
            use std::hash::{BuildHasher, RandomState};
            let id = RandomState::new().hash_one(start);
            let file = dir.join(format!("lumen-{id:016x}.part"));
            let output = File::create_new(&file).map_err(|e| e.to_string())?;
            let pending = Pending(file, label);
            let mut file = output;
            let mut buf = vec![0u8; 65536];
            let mut head = Vec::new();
            let mut size = 0u64;
            loop {
                running()?;
                let mut n = 0;
                check(WinHttpReadData(
                    req.0,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut n,
                ))?;
                if n == 0 {
                    break;
                }
                size += n as u64;
                if size > LIMIT {
                    return Err(too_big.into());
                }
                if head.len() < 1024 {
                    head.extend_from_slice(&buf[..(1024 - head.len()).min(n as usize)]);
                    if head.len() == 1024 && !head.windows(5).any(|v| v == b"%PDF-") {
                        return Err(invalid.into());
                    }
                }
                file.write_all(&buf[..n as usize])
                    .map_err(|e| e.to_string())?;
                p.bytes.store(size, Relaxed);
            }
            if !head.windows(5).any(|v| v == b"%PDF-") {
                return Err(invalid.into());
            }
            if expected.is_some_and(|n| size != n) {
                return Err("Incomplete PDF download.".into());
            }
            file.flush().map_err(|e| e.to_string())?;
            running()?;
            return Ok(pending);
        }
    }
    Err("Too many redirects.".into())
}

#[cfg(target_os="linux")]
include!("../../linux/src/download.rs");

#[test]
fn address_validation() {
    for bad in [
        "file:///C:/test.pdf",
        "javascript:alert(1)",
        "https://me:pw@example.org/a",
        "https://example.org/a\nb",
        "data:application/pdf,x",
        "http://[bad",
    ] {
        assert!(address(bad).is_err());
    }
    assert_eq!(
        address("https://example.org/a b.pdf?sig=1#p")
            .unwrap()
            .as_str(),
        "https://example.org/a%20b.pdf?sig=1#p"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "lumen-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&d).unwrap();
        d
    }
    #[test]
    fn duplicate_pdf_preserves_the_original() {
        let dir = temp("duplicate");
        let original = dir.join("file.pdf");
        fs::write(&original, b"original").unwrap();
        let part = dir.join("temp.part");
        fs::write(&part, b"new").unwrap();
        let second = Pending(part, "file".into()).save().unwrap();
        assert_eq!(second, dir.join("file (2).pdf"));
        assert_eq!(fs::read(&original).unwrap(), b"original");
        assert_eq!(fs::read(&second).unwrap(), b"new");
        fs::remove_file(second).unwrap();
        fs::remove_file(original).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn invalid_and_cancelled_downloads_leave_no_files() {
        let dir = temp("network");
        let p = Progress::default();
        for (response, expected) in [
            (
                "200 OK\r\nContent-Length: 12\r\n\r\n<html></html>",
                "did not return a PDF",
            ),
            ("200 OK\r\nContent-Length: 104857601\r\n\r\n", "100 MiB"),
            ("404 Not Found\r\nContent-Length: 0\r\n\r\n", "404"),
            (
                "302 Found\r\nLocation: file:///invalid.pdf\r\nContent-Length: 0\r\n\r\n",
                "Use a full",
            ),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = address(&format!(
                "http://{}/test.pdf",
                listener.local_addr().unwrap()
            ))
            .unwrap();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                write!(stream, "HTTP/1.1 {response}").unwrap();
            });
            let error = download(url, &dir, &p).err().unwrap();
            assert!(error.contains(expected), "{error}");
            server.join().unwrap();
        }
        p.stop.store(true, Relaxed);
        assert!(download(address("http://127.0.0.1:1/").unwrap(), &dir, &p)
            .err()
            .unwrap()
            .contains("cancelled"));
        fs::remove_dir(dir).unwrap();
    }
}
