fn main() {
    println!("cargo:rustc-check-cfg=cfg(deusex_shim)");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("../deusexe-launcher/assets/icon.ico");
    resource.set("ProductName", "Deus Exe");
    resource.set("FileDescription", "Deus Ex");
    resource.compile().expect("failed to embed Windows icon");

    let games = std::env::var("DEUSEX_GAMES_DIR")
        .unwrap_or_else(|_| format!("{}/Games/DeusEx", env!("CARGO_MANIFEST_DIR")));
    for (lib, sub) in [
        ("Core", "Core/Lib"),
        ("Engine", "Engine/Lib"),
        ("Window", "Window/Lib"),
        ("Extension", "Extension/Lib"),
        ("DeusEx", "DeusEx/Lib"),
    ] {
        println!("cargo:rustc-link-search=native={games}/{sub}");
        println!("cargo:rustc-link-lib=dylib={lib}");
    }

    if !std::path::Path::new(&format!("{games}/Core/Inc/Core.h")).exists() {
        println!(
            "cargo:warning=Games/DeusEx headers not found at {games}; engine device shim is disabled"
        );
        return;
    }

    println!("cargo:rerun-if-changed=shim/devices.cpp");
    println!("cargo:rerun-if-changed=shim/boot.cpp");
    let mut build = cc::Build::new();
    build.cpp(true).file("shim/devices.cpp").file("shim/boot.cpp");
    build
        .define("UNICODE", None)
        .define("_UNICODE", None)
        .define("WIN32", None)
        .define("NOMINMAX", None)
        .define("_USE_MATH_DEFINES", None)
        .flag("-Zc:forScope-")
        .flag("-Zc:wchar_t-")
        .flag("-Zc:twoPhase-")
        .flag("-permissive")
        .flag("-w");
    for inc in [
        "Core/Inc",
        "Engine/Inc",
        "Window/Inc",
        "Extension/Inc",
        "DeusEx/Inc",
    ] {
        build.include(format!("{games}/{inc}"));
    }
    build
        .flag_if_supported("/EHsc")
        .flag_if_supported("-fexceptions");
    build.compile("deusexe_devices");
    println!("cargo:rustc-link-arg=/NXCOMPAT:NO");
    println!("cargo:rustc-link-arg=/STACK:2097152");
    println!("cargo:rustc-link-arg=/LARGEADDRESSAWARE");
    println!("cargo:rustc-cfg=deusex_shim");
}
