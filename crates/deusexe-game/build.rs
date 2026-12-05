fn main() {
    println!("cargo:rustc-check-cfg=cfg(deusex_shim)");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let games = std::env::var("DEUSEX_GAMES_DIR").unwrap_or_else(|_| "Games/DeusEx".into());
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

    let mut build = cc::Build::new();
    build.cpp(true).file("shim/devices.cpp");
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
    println!("cargo:rustc-cfg=deusex_shim");
}
