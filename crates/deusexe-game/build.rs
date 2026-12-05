fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Point this at the Games/ directory extracted from games.zip.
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
}
