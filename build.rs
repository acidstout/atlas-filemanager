// Embed an application manifest that binds comctl32 v6 (without it common
// controls have no visual styles and SetWindowTheme is a silent no-op), plus
// the app icon and VERSIONINFO generated from Cargo metadata.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // hyas.exe's own imports (uxtheme, dwmapi, comctl32...) load from
        // System32 only, not from its folder (DLL planting). 0x800 =
        // LOAD_LIBRARY_SEARCH_SYSTEM32; honoured since Windows 10 1607.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' \
             name='Microsoft.Windows.Common-Controls' version='6.0.0.0' \
             processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("res/hyas.ico").canonicalize().expect("res/hyas.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts: Vec<u16> = version.split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    parts.resize(4, 0);
    let numeric = parts.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    let icon_path = icon.display().to_string().trim_start_matches(r"\\?\").replace('\\', "\\\\");
    let rc = format!(
        r#"#include <winver.h>
1 ICON "{icon_path}"
VS_VERSION_INFO VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEFLAGSMASK VS_FFI_FILEFLAGSMASK
FILEFLAGS 0
FILEOS VOS_NT_WINDOWS32
FILETYPE VFT_APP
FILESUBTYPE VFT2_UNKNOWN
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Hyas contributors"
      VALUE "FileDescription", "Hyas file manager"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "hyas"
      VALUE "LegalCopyright", "Atlas and Hyas contributors, AGPL-3.0-or-later"
      VALUE "OriginalFilename", "hyas.exe"
      VALUE "ProductName", "Hyas"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("hyas.rc");
    #[allow(clippy::disallowed_methods)] // reason: build script
    std::fs::write(&out, rc).unwrap();
    embed_resource::compile(&out, embed_resource::NONE).manifest_optional().unwrap();
}
