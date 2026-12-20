// Redirection is manual so every new target passes the same checks as a typed URL.
fn download(mut url: Url, dir: &Path, p: &Progress) -> Result<Pending> {
    use std::io::Read;

    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15))
        .build();
    let start = Instant::now();
    let check = || {
        if p.stop.load(Relaxed) {
            Err("Download cancelled.")
        } else if start.elapsed() >= Duration::from_secs(120) {
            Err("Download timed out.")
        } else {
            Ok(())
        }
    };
    for _ in 0..=5 {
        check()?;
        url.set_fragment(None);
        let response = agent
            .get(url.as_str())
            .timeout(Duration::from_secs(120).saturating_sub(start.elapsed()))
            .call()
            .map_err(|e| match e {
                ureq::Error::Status(n, _) => format!("Server returned HTTP {n}."),
                _ => "Could not download the PDF. Check the URL and connection.".to_string(),
            })?;
        if matches!(response.status(), 301 | 302 | 303 | 307 | 308) {
            let target = url
                .join(
                    response
                        .header("Location")
                        .ok_or("Missing redirect address")?,
                )
                .map_err(|_| "Invalid redirect address")?;
            let target = address(target.as_str())?;
            if url.scheme() == "https" && target.scheme() != "https" {
                return Err("Insecure redirect blocked.".into());
            }
            url = target;
            continue;
        }
        if response.status() != 200 {
            return Err(format!("Server returned HTTP {}.", response.status()));
        }
        let expected = response
            .header("Content-Length")
            .and_then(|v| v.parse().ok());
        let too_big = "This file exceeds the 100 MiB download limit.";
        if expected.is_some_and(|v| v > LIMIT) {
            return Err(too_big.into());
        }
        p.total.store(expected.unwrap_or(0), Relaxed);
        let name = url
            .path_segments()
            .and_then(|mut s| s.next_back())
            .unwrap_or("");
        let name = Path::new(name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .filter(|c| c.is_alphanumeric() || "-_".contains(*c))
            .take(54)
            .collect::<String>();
        let name = if name.is_empty() {
            "Web PDF".into()
        } else {
            name
        };
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = tempfile::Builder::new()
            .suffix(".part")
            .tempfile_in(dir)
            .map_err(|e| e.to_string())?;
        let (mut file, path) = tmp.keep().map_err(|e| e.to_string())?;
        let pending = Pending(path, name);
        let mut reader = response.into_reader();
        let mut buf = [0u8; 65536];
        let mut head = Vec::new();
        let mut size = 0;
        loop {
            check()?;
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            size += n as u64;
            if size > LIMIT {
                return Err(too_big.into());
            }
            head.extend_from_slice(&buf[..n.min(1024 - head.len())]);
            if head.len() == 1024 && !head.windows(5).any(|v| v == b"%PDF-") {
                return Err("This address did not return a PDF.".into());
            }
            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            p.bytes.store(size, Relaxed);
        }
        check()?;
        if !head.windows(5).any(|v| v == b"%PDF-") {
            return Err("This address did not return a PDF.".into());
        }
        if expected.is_some_and(|n| n != size) {
            return Err("Incomplete PDF download.".into());
        }
        file.sync_all().map_err(|e| e.to_string())?;
        return Ok(pending);
    }
    Err("Too many redirects.".into())
}
