use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/lumen.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let ico = PathBuf::from("assets/lumen.ico");
    if !ico.exists() { return; }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc = out.join("app.rc");
    let abs = std::fs::canonicalize(&ico).unwrap().display().to_string().replace("\\\\?\\", "").replace('\\', "/");
    std::fs::write(&rc, format!(r#"1 ICON "{abs}"
1 VERSIONINFO
FILEVERSION 1,0,0,0
PRODUCTVERSION 1,0,0,0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Lumen - G203 LIGHTSYNC"
      VALUE "ProductName", "Lumen"
      VALUE "FileVersion", "1.0.0"
      VALUE "ProductVersion", "1.0.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#)).unwrap();
    let obj = out.join("app_res.o");
    let ok = Command::new("windres").args(["-O", "coff", "-i"]).arg(&rc).arg("-o").arg(&obj).status().map(|s| s.success()).unwrap_or(false);
    if ok { println!("cargo:rustc-link-arg={}", obj.display()); }
}
