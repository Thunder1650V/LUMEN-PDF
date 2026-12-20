use std::{env, fs, path::PathBuf, process::Command};
// Write standard Win32 .res records so the GNU build only needs binutils.
fn record(out: &mut Vec<u8>, ty: u16, id: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    for n in [
        0xffff,
        ty,
        0xffff,
        id,
        0,
        0,
        if ty == 0 { 0 } else { 0x1030 },
        0,
        0,
        0,
        0,
        0,
    ] {
        out.extend_from_slice(&n.to_le_bytes())
    }
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0)
    }
}
fn main() {
    println!("cargo:rerun-if-env-changed=LUMEN_PAYLOAD");
    if let Some(payload) = env::var_os("LUMEN_PAYLOAD") {
        println!(
            "cargo:rerun-if-changed={}",
            PathBuf::from(payload).display()
        );
    }
    println!("cargo:rerun-if-changed=assets/lumen.ico");
    println!("cargo:rerun-if-changed=assets/Welcome.pdf");
    println!("cargo:rerun-if-changed=pdfium/bin/pdfium.dll");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let exe = out.ancestors().nth(3).unwrap();
    for (file, name) in [
        ("pdfium/bin/pdfium.dll", "pdfium.dll"),
        ("assets/Welcome.pdf", "Welcome.pdf"),
    ] {
        fs::copy(file, exe.join(name)).unwrap();
    }
    let ico = fs::read("assets/lumen.ico").unwrap();
    let mut res = vec![];
    record(&mut res, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for j in 0..u16::from_le_bytes([ico[4], ico[5]]) {
        let i = 6 + j as usize * 16;
        let val = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;
        let pos = val(i + 12);
        record(&mut res, 3, j + 1, &ico[pos..pos + val(i + 8)]);
        group.extend_from_slice(&ico[i..i + 12]);
        group.extend_from_slice(&(j + 1).to_le_bytes());
    }
    record(&mut res, 14, 1, &group);
    fs::write(out.join("app.res"), res).unwrap();
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        // Explorer and Task Manager read the viewer's name from VERSIONINFO.
        let version = env!("CARGO_PKG_VERSION");
        let numbers = version.replace('.', ",");
        fs::write(
            out.join("viewer.rc"),
            format!(
                r#"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "FileDescription", "LUMEN PDF\0"
   VALUE "ProductName", "LUMEN PDF\0"
   VALUE "FileVersion", "{version}\0"
   VALUE "ProductVersion", "{version}\0"
   VALUE "OriginalFilename", "LumenPDF.exe\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END
"#
            ),
        )
        .unwrap();
        assert!(Command::new("windres")
            .current_dir(&out)
            // This file is literal RC, so no C preprocessor is needed.
            .args([
                "--preprocessor=cmd",
                "--preprocessor-arg=/d",
                "--preprocessor-arg=/c",
                "--preprocessor-arg=type",
                "-J",
                "rc",
                "-O",
                "coff",
                "viewer.rc",
                "viewer.o"
            ])
            .status()
            .expect("Install MinGW binutils")
            .success());
        println!(
            "cargo:rustc-link-arg-bin=LumenPDF={}",
            out.join("viewer.o").display()
        );
        assert!(Command::new("windres")
            .current_dir(&out)
            .args(["-J", "res", "-O", "coff", "app.res", "app.o"])
            .status()
            .expect("Install MinGW binutils")
            .success());
        println!("cargo:rustc-link-arg={}", out.join("app.o").display());
    } else {
        println!("cargo:rustc-link-arg={}", out.join("app.res").display());
    }
}
