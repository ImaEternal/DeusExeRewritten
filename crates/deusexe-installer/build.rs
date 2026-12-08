use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let default_bin = manifest_dir.join("../../target/i686-pc-windows-msvc/release/deusexe.exe");
    let payload_path = std::env::var_os("DEUSEX_INSTALLER_PAYLOAD")
        .map(PathBuf::from)
        .unwrap_or(default_bin);

    println!("cargo:rerun-if-env-changed=DEUSEX_INSTALLER_PAYLOAD");
    println!("cargo:rerun-if-changed={}", payload_path.display());

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR not set"));
    let generated = if payload_path.is_file() {
        let abs = payload_path.canonicalize().unwrap_or(payload_path);
        let escaped = abs.display().to_string().replace('\\', "\\\\");
        format!("pub static PAYLOAD: &[u8] = include_bytes!(\"{escaped}\");\n")
    } else {
        println!(
            "cargo:warning=deusexe.exe payload not found at {}; building stub installer",
            payload_path.display()
        );
        "pub static PAYLOAD: &[u8] = &[];\n".to_owned()
    };
    std::fs::write(out_dir.join("payload.rs"), generated).expect("failed to write payload.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../deusexe-launcher/assets/icon.ico");
        resource.set("ProductName", "Deus Exe Installer");
        resource.set("FileDescription", "Deus Exe Installer");
        resource.compile().expect("failed to embed Windows icon");
    }
}
