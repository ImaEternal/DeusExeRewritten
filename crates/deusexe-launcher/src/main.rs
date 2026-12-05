#![cfg_attr(windows, windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use deusexe_core::cli::{ENV_GAME_NAME, ENV_LOCAL_DATA, Options};
use deusexe_core::ini::Ini;
use deusexe_core::paths::GamePaths;
use deusexe_core::settings::{DEFAULT_RES, MAX_GUI_SCALE, Settings};
use deusexe_core::{datadirs, dxvk, renderers};
use deusexe_modkit::{catalog, download, mods as modkit};
use deusexe_platform::{self as platform, Install};
use http::HeaderMap;
use serde::Deserialize;
use topcoat::context::{Cx, context};
use topcoat::router::content::{Form, RawForm};
use topcoat::router::{Router, page, route};
use topcoat::view::{View, view};

const ICON: &[u8] = include_bytes!("../assets/icon.png");
const HERO: &[u8] = include_bytes!("../assets/hero.jpg");

struct LauncherState {
    paths: GamePaths,
    install: Option<Install>,
    game_root: PathBuf,
}

#[tokio::main]
async fn main() {
    let mut opts = Options::parse(std::env::args().skip(1));
    opts.apply_environment(
        std::env::var_os(ENV_LOCAL_DATA),
        std::env::var_os(ENV_GAME_NAME),
    );

    let (system_dir, documents, install) = match std::env::var_os("DEUSEXE_SYSTEM_DIR") {
        Some(dir) => (PathBuf::from(dir), dirs::document_dir(), None),
        None => match platform::discover(None) {
            Some(install) => (
                install.system_dir.clone(),
                Some(install.documents_dir.clone()),
                Some(install),
            ),
            None => {
                let dir = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(Path::to_path_buf))
                    .unwrap_or_else(|| PathBuf::from("."));
                (dir, dirs::document_dir(), None)
            }
        },
    };
    let paths = GamePaths::resolve(&system_dir, documents.as_deref(), &opts);
    let game_root = install
        .as_ref()
        .map(|i| i.game_root.clone())
        .unwrap_or_else(|| paths.game_root.clone());

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".into());
    let url = format!("http://127.0.0.1:{port}");
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(900));
        open_browser(&url);
    });

    let router = Router::builder()
        .with(LauncherState {
            paths,
            install,
            game_root,
        })
        .page(settings_page)
        .page(mods_page)
        .page(downloads_page)
        .page(save)
        .page(launch)
        .page(activate_mod)
        .page(remove_mod)
        .page(install_from_file)
        .page(install_from_catalog)
        .page(open_data)
        .page(datadirs_page)
        .page(save_datadirs)
        .route(icon_asset)
        .route(hero_asset)
        .build();

    topcoat::start(router).await.unwrap();
}

fn asset(mime: &'static str, bytes: &'static [u8]) -> (HeaderMap, &'static [u8]) {
    let mut headers = HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static(mime),
    );
    headers.insert(
        http::header::CACHE_CONTROL,
        http::HeaderValue::from_static("public, max-age=86400"),
    );
    (headers, bytes)
}

#[route(GET "/assets/icon.png")]
async fn icon_asset(cx: &Cx) -> topcoat::Result<(HeaderMap, &'static [u8])> {
    let _ = cx;
    Ok(asset("image/png", ICON))
}

#[route(GET "/assets/hero.jpg")]
async fn hero_asset(cx: &Cx) -> topcoat::Result<(HeaderMap, &'static [u8])> {
    let _ = cx;
    Ok(asset("image/jpeg", HERO))
}

#[page("/")]
async fn settings_page(cx: &Cx) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let settings = load_settings(&state.paths);
    let notice = if state.paths.system_ini.exists() {
        String::new()
    } else {
        format!(
            "No config found at {}; defaults are shown.",
            state.paths.system_ini.display()
        )
    };
    render_settings(cx, settings, state, notice, Vec::new()).await
}

#[page("/mods")]
async fn mods_page(cx: &Cx) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let settings = load_settings(&state.paths);
    render_mods(cx, settings, state, String::new(), Vec::new()).await
}

#[page("/downloads")]
async fn downloads_page(cx: &Cx) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let settings = load_settings(&state.paths);
    render_downloads(cx, settings, state, String::new(), Vec::new()).await
}

#[page("/datadirs")]
async fn datadirs_page(cx: &Cx) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    render_datadirs(cx, state, String::new(), Vec::new()).await
}

#[page(POST "/datadirs/save")]
async fn save_datadirs(cx: &Cx, RawForm(bytes): RawForm) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let pairs: Vec<(String, String)> = form_urlencoded::parse(&bytes).into_owned().collect();
    let mut encoded: HashMap<String, String> = HashMap::new();
    for (key, value) in &pairs {
        if let Some(index) = key.strip_prefix('e') {
            encoded.insert(index.to_owned(), value.clone());
        }
    }
    let mut checked = Vec::new();
    for (key, _) in &pairs {
        if let Some(index) = key.strip_prefix('d') {
            if let Some(value) = encoded.get(index) {
                for entry in value.split('|').filter(|e| !e.is_empty()) {
                    checked.push(entry.to_owned());
                }
            }
        }
    }

    let mut system = read_ini(&state.paths.system_ini).unwrap_or_default();
    let defaults = read_ini(&state.paths.system_dir.join("Default.ini"))
        .map(|ini| datadirs::default_paths(&ini))
        .unwrap_or_default();
    datadirs::apply(&mut system, &defaults, &checked);
    write_ini(&state.paths.system_ini, &system)?;
    render_datadirs(cx, state, "Data directories saved.".into(), Vec::new()).await
}

#[page(POST "/save")]
async fn save(cx: &Cx, Form(form): Form<SettingsForm>) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    match form.into_settings() {
        Ok(settings) => {
            persist(&state.paths, &settings)?;
            render_settings(cx, settings, state, "Settings saved.".into(), Vec::new()).await
        }
        Err(errors) => {
            let current = load_settings(&state.paths);
            render_settings(cx, current, state, String::new(), errors).await
        }
    }
}

#[page(POST "/launch")]
async fn launch(cx: &Cx) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let settings = load_settings(&state.paths);
    match launch_game(state, &settings) {
        Ok(message) => render_settings(cx, settings, state, message, Vec::new()).await,
        Err(error) => render_settings(cx, settings, state, String::new(), vec![error]).await,
    }
}

#[page(POST "/mods/activate")]
async fn activate_mod(cx: &Cx, Form(form): Form<NameForm>) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let mut settings = load_settings(&state.paths);
    let name = form.name.trim();

    if name.is_empty() || name == "__base" {
        settings.active_mod.clear();
    } else {
        let installed = modkit::scan(&state.game_root);
        if !installed.iter().any(|m| m.name == name) {
            let mut current = load_settings(&state.paths);
            current.active_mod = settings.active_mod;
            return render_mods(
                cx,
                current,
                state,
                String::new(),
                vec![format!("'{name}' is no longer installed.")],
            )
            .await;
        }
        settings.active_mod = name.to_owned();
    }

    persist(&state.paths, &settings)?;
    render_mods(
        cx,
        settings,
        state,
        "Active mod updated.".into(),
        Vec::new(),
    )
    .await
}

#[page(POST "/mods/remove")]
async fn remove_mod(cx: &Cx, Form(form): Form<NameForm>) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let mut settings = load_settings(&state.paths);
    match modkit::remove(&state.game_root, &form.name) {
        Ok(_) => {
            if settings.active_mod.eq_ignore_ascii_case(&form.name) {
                settings.active_mod.clear();
                let _ = persist(&state.paths, &settings);
            }
            let settings = load_settings(&state.paths);
            render_mods(
                cx,
                settings,
                state,
                format!("Removed '{}'.", form.name),
                Vec::new(),
            )
            .await
        }
        Err(error) => render_mods(cx, settings, state, String::new(), vec![error]).await,
    }
}

#[page(POST "/mods/install")]
async fn install_from_file(
    cx: &Cx,
    Form(form): Form<InstallFileForm>,
) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let settings = load_settings(&state.paths);
    let archive = PathBuf::from(form.path.trim());
    if archive.as_os_str().is_empty() || !archive.is_file() {
        return render_mods(
            cx,
            settings,
            state,
            String::new(),
            vec!["Enter the path to a downloaded ZIP archive.".into()],
        )
        .await;
    }
    match download::install_archive(&state.game_root, form.name.trim(), &archive) {
        Ok(path) => {
            render_mods(
                cx,
                settings,
                state,
                format!("Installed '{}' into {}.", form.name, path.display()),
                Vec::new(),
            )
            .await
        }
        Err(error) => render_mods(cx, settings, state, String::new(), vec![error]).await,
    }
}

#[page(POST "/downloads/install")]
async fn install_from_catalog(
    cx: &Cx,
    Form(form): Form<CatalogForm>,
) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let settings = load_settings(&state.paths);

    let Some(entry) = catalog::by_id(&form.id) else {
        return render_downloads(
            cx,
            settings,
            state,
            String::new(),
            vec!["Unknown mod.".into()],
        )
        .await;
    };

    if !entry.automatic {
        return render_downloads(
            cx,
            settings,
            state,
            String::new(),
            vec![format!(
                "{} ships as an installer and cannot be installed automatically. Open its ModDB page and run the installer by hand.",
                entry.name
            )],
        )
        .await;
    }
    let Some(file_id) = entry.download_id else {
        return render_downloads(
            cx,
            settings,
            state,
            String::new(),
            vec![format!("{} has no curated download yet.", entry.name)],
        )
        .await;
    };

    let folder = catalog::folder_name(entry);
    let mod_name = entry.name.to_owned();
    let game_root = state.game_root.clone();
    let outcome = std::thread::spawn(move || -> Result<String, String> {
        download::moddb_install(&game_root, &folder, file_id).map(|p| p.display().to_string())
    })
    .join()
    .unwrap_or_else(|_| Err("installer thread panicked".into()));

    match outcome {
        Ok(path) => {
            render_downloads(
                cx,
                settings,
                state,
                format!("Installed {mod_name} into {path}."),
                Vec::new(),
            )
            .await
        }
        Err(error) => {
            render_downloads(
                cx,
                settings,
                state,
                String::new(),
                vec![
                format!("Could not install {mod_name} automatically: {error}"),
                "If the mirror is gone, open the ModDB page and install the ZIP from the Mods tab."
                    .into(),
            ],
            )
            .await
        }
    }
}

#[page(POST "/open-data")]
async fn open_data(cx: &Cx) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let settings = load_settings(&state.paths);
    let dir = state.paths.data_dir_or_game_root().to_path_buf();
    let opened = open_folder(&dir);
    match opened {
        Ok(()) => {
            render_settings(
                cx,
                settings,
                state,
                format!("Opened {}.", dir.display()),
                Vec::new(),
            )
            .await
        }
        Err(error) => render_settings(cx, settings, state, String::new(), vec![error]).await,
    }
}

fn open_folder(dir: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open {}: {e}", dir.display()))
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open {}: {e}", dir.display()))
    }
}

fn launch_game(state: &LauncherState, settings: &Settings) -> Result<String, String> {
    let install = state
        .install
        .as_ref()
        .ok_or_else(|| "No Deus Ex installation found. Set DEUSEX_DIR.".to_owned())?;

    #[cfg(windows)]
    {
        let mut command = std::process::Command::new(&install.executable);
        command.current_dir(&install.system_dir);
        if !settings.active_mod.is_empty() {
            command.arg("-gamename").arg(&settings.active_mod);
        }
        command
            .spawn()
            .map_err(|e| format!("Could not launch the game: {e}"))?;
        let suffix = if settings.active_mod.is_empty() {
            String::new()
        } else {
            format!(" with '{}'", settings.active_mod)
        };
        Ok(format!("Started Deus Ex{suffix}."))
    }
    #[cfg(not(windows))]
    {
        let _ = (install, settings);
        Err("Launching the game is Windows-only.".into())
    }
}

// ---------------------------------------------------------------- views

#[topcoat::view::component]
async fn sidebar(cx: &Cx, active: String, game_root: String) -> topcoat::Result<impl View> {
    Ok(view! {
        <aside>
            <a class="brand" href="/">
                <img src="/assets/icon.png" alt="">
                <span>"DEUS EXE"<em>"R E W R I T T E N"</em></span>
            </a>
            <nav>
                <a href="/" class=(if active == "settings" { "active" } else { "" })><b></b>"SETTINGS"</a>
                <a href="/mods" class=(if active == "mods" { "active" } else { "" })><b></b>"MODS"</a>
                <a href="/datadirs" class=(if active == "datadirs" { "active" } else { "" })><b></b>"DATA DIRS"</a>
                <a href="/downloads" class=(if active == "downloads" { "active" } else { "" })><b></b>"DOWNLOADER"</a>
            </nav>
            <div class="side-note">
                <p>"GAME DIRECTORY"</p>
                <code>(game_root)</code>
            </div>
        </aside>
    })
}

#[topcoat::view::component]
async fn page_head(cx: &Cx, title: String, subtitle: String) -> topcoat::Result<impl View> {
    Ok(view! {
        <header>
            <p class="kicker">"DEUS EX // LAUNCHER"</p>
            <h1>(title)</h1>
            <p class="sub">(subtitle)</p>
        </header>
    })
}

#[topcoat::view::component]
async fn messages(cx: &Cx, notice: String, errors: Vec<String>) -> topcoat::Result<impl View> {
    Ok(view! {
        if !notice.is_empty() {
            <p class="notice">(notice)</p>
        }
        if !errors.is_empty() {
            <div class="errors">
                <strong>"Not saved"</strong>
                <ul>
                    for e in &errors {
                        <li>(e)</li>
                    }
                </ul>
            </div>
        }
    })
}

async fn render_settings(
    cx: &Cx,
    s: Settings,
    state: &LauncherState,
    notice: String,
    errors: Vec<String>,
) -> topcoat::Result<impl View> {
    let mode = if s.borderless {
        "borderless"
    } else if s.fullscreen {
        "fullscreen"
    } else {
        "windowed"
    };
    let data_dir = state.paths.data_dir_or_game_root().display().to_string();
    let system_ini = state.paths.system_ini.display().to_string();
    let has_dxvk = state.paths.system_dir.join("dxvk.conf").exists();
    let active_label = if s.active_mod.is_empty() {
        "Base game".to_owned()
    } else {
        s.active_mod.clone()
    };
    let game_root = state.game_root.display().to_string();
    let active_mod = s.active_mod.clone();
    let mut resolutions = display_resolutions();
    if !resolutions.contains(&(s.res_x, s.res_y)) {
        resolutions.push((s.res_x, s.res_y));
        resolutions.sort_by_key(|(w, h)| (*w, *h));
    }
    let current_res = format!("{}x{}", s.res_x, s.res_y);
    let is_standard = resolutions
        .iter()
        .any(|(w, h)| format!("{w}x{h}") == current_res);
    let renderer_list = renderers::discover(&state.paths.system_dir);

    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"Configuration // Deus Exe"</title>
                <link rel="icon" type="image/png" href="/assets/icon.png">
                <style>(STYLE)</style>
            </head>
            <body>
                <div class="backdrop"></div>
                <div class="scanlines"></div>
                <div class="frame">
                    sidebar(active: "settings".to_string(), game_root: game_root)
                    <main>
                        page_head(title: "Configuration".to_string(), subtitle: "Every option from the original Deus Exe, rebuilt as a native Rust launcher.".to_string())

                        <section class="launchbar">
                            <div>
                                <p class="kicker">"READY TO RUN"</p>
                                <p class="modname">(active_label)</p>
                            </div>
                            <form method="post" action="/launch">
                                <button class="launch" type="submit">"LAUNCH"</button>
                            </form>
                        </section>

                        messages(notice: notice, errors: errors)

                        <form method="post" action="/save" class="settings">
                            <input type="hidden" name="active_mod" value=(active_mod)>

                            <section class="panel">
                                <h2>"Display"</h2>
                                <div class="row">
                                    <label>"Window mode"</label>
                                    <div class="choices">
                                        <label class="radio"><input type="radio" name="mode" value="borderless" checked=(mode == "borderless")><span>"Borderless"</span></label>
                                        <label class="radio"><input type="radio" name="mode" value="fullscreen" checked=(mode == "fullscreen")><span>"Fullscreen"</span></label>
                                        <label class="radio"><input type="radio" name="mode" value="windowed" checked=(mode == "windowed")><span>"Windowed"</span></label>
                                    </div>
                                </div>
                                <div class="row">
                                    <label></label>
                                    <label class="toggle"><input type="checkbox" name="borderless_all_monitors" checked=(s.borderless_all_monitors)><i></i><span>"Span borderless across all monitors"</span></label>
                                </div>
                                <div class="row">
                                    <label>"Resolution"</label>
                                    <div class="pair">
                                        <select name="res_choice">
                                            for (w, h) in &resolutions {
                                                <option value=(format!("{w}x{h}")) selected=(format!("{w}x{h}") == current_res)>(format!("{w} x {h}"))</option>
                                            }
                                            <option value="custom" selected=(!is_standard)>"Custom"</option>
                                        </select>
                                        <input type="number" name="res_x" min="1" max="16384" value=(s.res_x) title="Custom width">
                                        <span class="x">"x"</span>
                                        <input type="number" name="res_y" min="1" max="16384" value=(s.res_y) title="Custom height">
                                    </div>
                                </div>
                                <div class="row">
                                    <label>"Colour depth"</label>
                                    <div class="choices">
                                        <label class="radio"><input type="radio" name="bit_depth" value="16" checked=(s.bit_depth == 16)><span>"16-bit"</span></label>
                                        <label class="radio"><input type="radio" name="bit_depth" value="32" checked=(s.bit_depth == 32)><span>"32-bit"</span></label>
                                    </div>
                                </div>
                                <div class="row">
                                    <label>"Field of view"</label>
                                    <div class="pair">
                                        <label class="toggle compact"><input type="checkbox" name="auto_fov" checked=(s.auto_fov)><i></i><span>"Auto"</span></label>
                                        <input type="number" name="fov" min="60" max="150" step="0.1" value=(s.fov)>
                                    </div>
                                </div>
                                <div class="row">
                                    <label>"GUI scale"</label>
                                    <select name="gui_scale">
                                        for n in 0..=MAX_GUI_SCALE {
                                            <option value=(n) selected=(n == s.gui_scale)>(if n == 0 { "Off".to_string() } else { format!("x{n}") })</option>
                                        }
                                    </select>
                                </div>
                                <div class="row">
                                    <label>"Renderer"</label>
                                    <input type="text" name="renderer" value=(s.renderer) list="renderers">
                                    <datalist id="renderers">
                                        for r in &renderer_list {
                                            <option value=(r.class.clone()) label=(r.caption.clone())>(r.caption.clone())</option>
                                        }
                                    </datalist>
                                </div>
                                <div class="row">
                                    <label></label>
                                    <label class="toggle"><input type="checkbox" name="detail_textures" checked=(s.detail_textures)><i></i><span>"Detail textures"</span></label>
                                </div>
                            </section>

                            <section class="panel">
                                <h2>"Fixes"</h2>
                                <label class="toggle"><input type="checkbox" name="raw_input" checked=(s.raw_input)><i></i><span>"Raw mouse input"<em>"Removes Windows mouse acceleration"</em></span></label>
                                <label class="toggle"><input type="checkbox" name="subtitle_fix" checked=(s.subtitle_fix)><i></i><span>"Subtitle fix"<em>"Keeps cinematics correct on wide screens"</em></span></label>
                                <label class="toggle"><input type="checkbox" name="single_cpu" checked=(s.single_cpu)><i></i><span>"Single CPU core"<em>"Legacy compatibility"</em></span></label>
                                <label class="toggle"><input type="checkbox" name="verbose_logging" checked=(s.verbose_logging)><i></i><span>"Verbose logging"<em>"Timestamp every log line"</em></span></label>
                            </section>

                            <section class="panel">
                                <h2>"Audio and timing"</h2>
                                <label class="toggle"><input type="checkbox" name="direct_sound" checked=(s.direct_sound)><i></i><span>"DirectSound"</span></label>
                                <div class="row">
                                    <label>"Audio latency"</label>
                                    <div class="pair">
                                        <input type="number" name="audio_latency" min="0" max="1000" value=(s.audio_latency)>
                                        <span class="unit">"ms"</span>
                                    </div>
                                </div>
                                <div class="row">
                                    <label>"FPS limit"</label>
                                    <div class="pair">
                                        <input type="number" name="fps_limit" min="0" max="1000" value=(s.fps_limit)>
                                        <span class="unit">"0 = unlimited"</span>
                                    </div>
                                </div>
                                if has_dxvk {
                                    <p class="hint">"dxvk.conf stays in sync with the FPS limit."</p>
                                }
                            </section>

                            <div class="actions">
                                <button type="submit">"SAVE SETTINGS"</button>
                            </div>
                        </form>

                        <section class="paths">
                            <p><span>"CONFIG"</span><code>(system_ini)</code></p>
                            <p><span>"DATA"</span><code>(data_dir)</code></p>
                            <form method="post" action="/open-data" class="open-data">
                                <button type="submit" class="ghost">"OPEN SAVE FOLDER"</button>
                            </form>
                        </section>

                        <footer>
                            <p>"Deus Ex is © Ion Storm / Eidos. Artwork is read from the game and this project only."</p>
                            <p>"Deus Exe Rewritten // Rust"</p>
                        </footer>
                    </main>
                </div>
            </body>
        </html>
    })
}

async fn render_mods(
    cx: &Cx,
    s: Settings,
    state: &LauncherState,
    notice: String,
    errors: Vec<String>,
) -> topcoat::Result<impl View> {
    let installed = modkit::scan(&state.game_root);
    let active = s.active_mod.clone();
    let base_active = active.is_empty();
    let game_root = state.game_root.display().to_string();
    let subtitle = format!(
        "{} installed in {}",
        installed.len(),
        state.game_root.display()
    );

    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"Mods // Deus Exe"</title>
                <link rel="icon" type="image/png" href="/assets/icon.png">
                <style>(STYLE)</style>
            </head>
            <body>
                <div class="backdrop"></div>
                <div class="scanlines"></div>
                <div class="frame">
                    sidebar(active: "mods".to_string(), game_root: game_root.clone())
                    <main>
                        page_head(title: "Mods".to_string(), subtitle: subtitle)

                        messages(notice: notice, errors: errors)

                        <section class="panel">
                            <h2>"Installed mods"</h2>
                            <p class="hint">"Mods are folders next to the game with their own System directory. The active mod is passed as -gamename when the game starts."</p>

                            <div class="modrow base">
                                <div>
                                    <p class="modname">"Base game"</p>
                                    <p class="muted">"No mods, original campaign"</p>
                                </div>
                                if base_active {
                                    <span class="chip on">"ACTIVE"</span>
                                } else {
                                    <form method="post" action="/mods/activate">
                                        <input type="hidden" name="name" value="__base">
                                        <button type="submit" class="ghost">"USE"</button>
                                    </form>
                                }
                            </div>

                            if installed.is_empty() {
                                <p class="empty">"No mods installed yet. Download one below or install a ZIP you already have."</p>
                            }

                            for m in &installed {
                                <div class="modrow">
                                    <div>
                                        <p class="modname">(m.name.clone())</p>
                                        <p class="muted">(m.path.display().to_string())</p>
                                    </div>
                                    <div class="modactions">
                                        if active.eq_ignore_ascii_case(&m.name) {
                                            <span class="chip on">"ACTIVE"</span>
                                        } else {
                                            <form method="post" action="/mods/activate">
                                                <input type="hidden" name="name" value=(m.name.clone())>
                                                <button type="submit" class="ghost">"USE"</button>
                                            </form>
                                        }
                                        <form method="post" action="/mods/remove" onsubmit="return confirm('Remove this mod and delete its files?')">
                                            <input type="hidden" name="name" value=(m.name.clone())>
                                            <button type="submit" class="danger">"REMOVE"</button>
                                        </form>
                                    </div>
                                </div>
                            }
                        </section>

                        <section class="panel">
                            <h2>"Install from archive"</h2>
                            <p class="hint">"Point this at a ZIP you downloaded from ModDB. The archive is extracted next to the game and never overwrites an existing mod folder."</p>
                            <form method="post" action="/mods/install" class="inline-form">
                                <div class="row">
                                    <label>"Folder name"</label>
                                    <input type="text" name="name" placeholder="GMDX">
                                </div>
                                <div class="row">
                                    <label>"ZIP path"</label>
                                    <input type="text" name="path" placeholder="C:\\Downloads\\gmdx.zip">
                                </div>
                                <button type="submit" class="ghost">"INSTALL ARCHIVE"</button>
                            </form>
                        </section>

                        <footer>
                            <p>"Deus Ex is © Ion Storm / Eidos. Artwork is read from the game and this project only."</p>
                            <p>"Deus Exe Rewritten // Rust"</p>
                        </footer>
                    </main>
                </div>
            </body>
        </html>
    })
}

async fn render_downloads(
    cx: &Cx,
    _s: Settings,
    state: &LauncherState,
    notice: String,
    errors: Vec<String>,
) -> topcoat::Result<impl View> {
    let installed = modkit::scan(&state.game_root);
    let names: Vec<String> = installed.iter().map(|m| m.name.clone()).collect();
    let game_root = state.game_root.display().to_string();

    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"Downloader // Deus Exe"</title>
                <link rel="icon" type="image/png" href="/assets/icon.png">
                <style>(STYLE)</style>
            </head>
            <body>
                <div class="backdrop"></div>
                <div class="scanlines"></div>
                <div class="frame">
                    sidebar(active: "downloads".to_string(), game_root: game_root)
                    <main>
                        page_head(title: "Downloader".to_string(), subtitle: "One-click installs for the classics, including Revision’s WIM content package.".to_string())

                        messages(notice: notice, errors: errors)

                        <section class="panel">
                            <h2>"Popular mods"</h2>
                            <p class="hint">"Install downloads through ModDB's mirror, unpacks archives, runs Inno/NSIS extraction and merges Revision's WIM content automatically."</p>
                            <div class="catalog">
                                for entry in catalog::MODS {
                                    <article class="modcard">
                                        <div class="modcard-head">
                                            <h3>(entry.name)</h3>
                                            if catalog::installed_name(entry, &names).is_some() {
                                                <span class="chip on">"INSTALLED"</span>
                                            }
                                        </div>
                                        <p>(entry.blurb)</p>
                                        <p class="format">(entry.note)</p>
                                        <div class="modcard-actions">
                                            <a class="link" href=(entry.page) target="_blank" rel="noopener">"OPEN MODDB"</a>
                                            if catalog::installed_name(entry, &names).is_none() {
                                                if entry.automatic {
                                                    <form method="post" action="/downloads/install">
                                                        <input type="hidden" name="id" value=(entry.id)>
                                                        <button type="submit" class="ghost">"INSTALL"</button>
                                                    </form>
                                                } else {
                                                    <span class="chip">"MANUAL"</span>
                                                }
                                            }
                                        </div>
                                    </article>
                                }
                            </div>
                        </section>

                        <footer>
                            <p>"Deus Ex is © Ion Storm / Eidos. Artwork is read from the game and this project only."</p>
                            <p>"Deus Exe Rewritten // Rust"</p>
                        </footer>
                    </main>
                </div>
            </body>
        </html>
    })
}

struct DataDirRow {
    dir: String,
    entries: Vec<String>,
    checked: bool,
}

fn data_dir_rows(state: &LauncherState, system: &Ini) -> (Vec<DataDirRow>, Vec<String>) {
    let defaults = read_ini(&state.paths.system_dir.join("Default.ini"))
        .map(|ini| datadirs::default_paths(&ini))
        .unwrap_or_default();
    let current = datadirs::current_paths(system);
    let ints = datadirs::current_int_paths(system);
    let all: Vec<&String> = current.iter().chain(ints.iter()).collect();

    let mut rows: Vec<DataDirRow> = datadirs::scan(&state.game_root)
        .into_iter()
        .map(|candidate| DataDirRow {
            checked: candidate
                .entries
                .iter()
                .any(|entry| all.iter().any(|value| value.eq_ignore_ascii_case(entry))),
            dir: candidate.dir,
            entries: candidate.entries,
        })
        .collect();

    for entry in all {
        if defaults.iter().any(|d| d.eq_ignore_ascii_case(entry)) {
            continue;
        }
        if rows
            .iter()
            .any(|row| row.entries.iter().any(|e| e.eq_ignore_ascii_case(entry)))
        {
            continue;
        }
        rows.push(DataDirRow {
            dir: entry.clone(),
            entries: vec![entry.clone()],
            checked: true,
        });
    }
    (rows, defaults)
}

async fn render_datadirs(
    cx: &Cx,
    state: &LauncherState,
    notice: String,
    errors: Vec<String>,
) -> topcoat::Result<impl View> {
    let system = read_ini(&state.paths.system_ini).unwrap_or_default();
    let (rows, defaults) = data_dir_rows(state, &system);
    let game_root = state.game_root.display().to_string();

    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"Data directories // Deus Exe"</title>
                <link rel="icon" type="image/png" href="/assets/icon.png">
                <style>(STYLE)</style>
            </head>
            <body>
                <div class="backdrop"></div>
                <div class="scanlines"></div>
                <div class="frame">
                    sidebar(active: "datadirs".to_string(), game_root: game_root)
                    <main>
                        page_head(title: "Data directories".to_string(), subtitle: "Choose which folders the game loads packages, maps and .int overrides from.".to_string())

                        messages(notice: notice, errors: errors)

                        <form method="post" action="/datadirs/save">
                            <section class="panel">
                                <h2>"Custom paths"</h2>
                                <p class="hint">"Checked folders are written as Paths entries in [Core.System]; .int folders go to [DeusExe] IntPaths instead. Defaults stay untouched."</p>
                                if rows.is_empty() {
                                    <p class="empty">"No package folders found under the game directory."</p>
                                }
                                for (i, row) in rows.iter().enumerate() {
                                    <label class="dirrow">
                                        <input type="checkbox" name=(format!("d{i}")) checked=(row.checked)>
                                        <input type="hidden" name=(format!("e{i}")) value=(row.entries.join("|"))>
                                        <span>
                                            <b>(row.dir.clone())</b>
                                            <em>(row.entries.join("  /  "))</em>
                                        </span>
                                    </label>
                                }
                                <div class="actions">
                                    <button type="submit">"SAVE DATA DIRECTORIES"</button>
                                </div>
                            </section>
                        </form>

                        <section class="panel">
                            <h2>"Always loaded"</h2>
                            <p class="hint">"From Default.ini; these are re-added automatically and cannot be disabled."</p>
                            <ul class="plain">
                                for path in &defaults {
                                    <li><code>(path)</code></li>
                                }
                            </ul>
                        </section>

                        <footer>
                            <p>"Deus Ex is © Ion Storm / Eidos. Artwork is read from the game and this project only."</p>
                            <p>"Deus Exe Rewritten // Rust"</p>
                        </footer>
                    </main>
                </div>
            </body>
        </html>
    })
}

fn open_browser(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn display_resolutions() -> Vec<(u32, u32)> {
    #[cfg(windows)]
    {
        deusexe_win::resolutions()
    }
    #[cfg(not(windows))]
    {
        deusexe_core::display::fallback_resolutions()
    }
}

fn load_settings(paths: &GamePaths) -> Settings {
    let system = read_ini(&paths.system_ini).unwrap_or_default();
    let user = read_ini(&paths.user_ini).unwrap_or_default();
    Settings::load(&system, &user)
}

fn read_ini(path: &Path) -> Option<Ini> {
    std::fs::read(path).ok().map(|b| Ini::parse_bytes(&b))
}

fn persist(paths: &GamePaths, settings: &Settings) -> std::io::Result<()> {
    let mut system = read_ini(&paths.system_ini).unwrap_or_default();
    let mut user = read_ini(&paths.user_ini).unwrap_or_default();
    settings.save(&mut system, &mut user);

    write_ini(&paths.system_ini, &system)?;
    write_ini(&paths.user_ini, &user)?;
    update_dxvk(&paths.system_dir, settings.fps_limit as i64)?;
    Ok(())
}

fn write_ini(path: &Path, ini: &Ini) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, ini.to_bytes())
}

fn update_dxvk(system_dir: &Path, fps: i64) -> std::io::Result<()> {
    let path = system_dir.join("dxvk.conf");
    if !path.exists() {
        return Ok(());
    }
    let content = std::fs::read(&path)?;
    let text = String::from_utf8_lossy(&content);
    let updated = dxvk::update(&text, fps);
    if updated != text {
        std::fs::write(&path, updated)?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct NameForm {
    name: String,
}

#[derive(Deserialize)]
struct InstallFileForm {
    name: String,
    path: String,
}

#[derive(Deserialize)]
struct CatalogForm {
    id: String,
}

#[derive(Deserialize)]
struct SettingsForm {
    mode: String,
    borderless_all_monitors: Option<String>,
    res_choice: String,
    res_x: String,
    res_y: String,
    bit_depth: String,
    auto_fov: Option<String>,
    fov: String,
    gui_scale: String,
    subtitle_fix: Option<String>,
    renderer: String,
    detail_textures: Option<String>,
    raw_input: Option<String>,
    direct_sound: Option<String>,
    audio_latency: String,
    fps_limit: String,
    single_cpu: Option<String>,
    verbose_logging: Option<String>,
    active_mod: Option<String>,
}

impl SettingsForm {
    fn into_settings(&self) -> Result<Settings, Vec<String>> {
        let mut errors = Vec::new();

        let mode = match self.mode.as_str() {
            "borderless" | "fullscreen" | "windowed" => self.mode.as_str(),
            _ => {
                errors.push("Unknown display mode.".into());
                "borderless"
            }
        };

        let (res_x, res_y) = if self.res_choice == "custom" {
            (
                parse_u32(&self.res_x, "Horizontal resolution", 1, 16384, &mut errors),
                parse_u32(&self.res_y, "Vertical resolution", 1, 16384, &mut errors),
            )
        } else {
            match self.res_choice.split_once('x') {
                Some((w, h)) => match (w.parse::<u32>(), h.parse::<u32>()) {
                    (Ok(w), Ok(h)) if (1..=16384).contains(&w) && (1..=16384).contains(&h) => {
                        (w, h)
                    }
                    _ => {
                        errors.push(format!("Unknown resolution '{}'.", self.res_choice));
                        (DEFAULT_RES.0, DEFAULT_RES.1)
                    }
                },
                None => {
                    errors.push(format!("Unknown resolution '{}'.", self.res_choice));
                    (DEFAULT_RES.0, DEFAULT_RES.1)
                }
            }
        };
        let bit_depth = match self.bit_depth.as_str() {
            "16" => 16,
            "32" => 32,
            other => {
                errors.push(format!("Colour depth must be 16 or 32, not '{other}'."));
                32
            }
        };
        let fov = parse_f32(&self.fov, "Field of view", 60.0, 150.0, &mut errors);
        let gui_scale = parse_u32(
            &self.gui_scale,
            "GUI scale",
            0,
            MAX_GUI_SCALE as u32,
            &mut errors,
        ) as u8;
        let audio_latency =
            parse_u32(&self.audio_latency, "Audio latency", 0, 1000, &mut errors) as i32;
        let fps_limit = parse_u32(&self.fps_limit, "FPS limit", 0, 1000, &mut errors) as i32;

        let renderer = self.renderer.trim().to_owned();
        if renderer.is_empty() {
            errors.push("Renderer must not be empty.".into());
        }

        if !errors.is_empty() {
            return Err(errors);
        }

        Ok(Settings {
            borderless: mode == "borderless",
            borderless_all_monitors: mode == "borderless" && self.borderless_all_monitors.is_some(),
            fullscreen: mode == "fullscreen",
            res_x: fallback_zero(res_x, DEFAULT_RES.0),
            res_y: fallback_zero(res_y, DEFAULT_RES.1),
            bit_depth,
            auto_fov: self.auto_fov.is_some(),
            fov,
            gui_scale,
            subtitle_fix: self.subtitle_fix.is_some(),
            renderer,
            detail_textures: self.detail_textures.is_some(),
            raw_input: self.raw_input.is_some(),
            direct_sound: self.direct_sound.is_some(),
            audio_latency,
            fps_limit,
            single_cpu: self.single_cpu.is_some(),
            verbose_logging: self.verbose_logging.is_some(),
            active_mod: self
                .active_mod
                .clone()
                .unwrap_or_default()
                .trim()
                .to_owned(),
        })
    }
}

fn fallback_zero(value: u32, fallback: u32) -> u32 {
    if value == 0 { fallback } else { value }
}

fn parse_u32(raw: &str, label: &str, min: u32, max: u32, errors: &mut Vec<String>) -> u32 {
    match raw.trim().parse::<u32>() {
        Ok(v) if (min..=max).contains(&v) => v,
        Ok(v) => {
            errors.push(format!("{label} must be between {min} and {max}, not {v}."));
            min
        }
        Err(_) => {
            errors.push(format!("{label} is not a number."));
            min
        }
    }
}

fn parse_f32(raw: &str, label: &str, min: f32, max: f32, errors: &mut Vec<String>) -> f32 {
    match raw.trim().parse::<f32>() {
        Ok(v) if v.is_finite() && (min..=max).contains(&v) => v,
        Ok(v) => {
            errors.push(format!("{label} must be between {min} and {max}, not {v}."));
            min
        }
        Err(_) => {
            errors.push(format!("{label} is not a number."));
            min
        }
    }
}

const STYLE: &str = r#"
:root {
    color-scheme: dark;
    --bg: #05080d;
    --panel: rgba(9, 17, 26, 0.86);
    --panel-2: rgba(12, 23, 35, 0.92);
    --line: rgba(86, 164, 214, 0.28);
    --line-hot: rgba(120, 210, 255, 0.55);
    --text: #c7d6e2;
    --dim: #7c93a6;
    --cyan: #58c8e8;
    --amber: #e8b45a;
    --red: #e06c6c;
    --green: #79d69a;
}
* { box-sizing: border-box; }
html, body { min-height: 100%; }
body {
    margin: 0;
    background: var(--bg);
    color: var(--text);
    font: 14px/1.55 "Segoe UI", "Bahnschrift", "Trebuchet MS", system-ui, sans-serif;
    letter-spacing: .01em;
}
.backdrop {
    position: fixed; inset: -4%;
    background: url("/assets/hero.jpg") center / cover no-repeat;
    filter: brightness(.32) saturate(.75) contrast(1.05);
    animation: drift 46s ease-in-out infinite alternate;
    z-index: -2;
}
@keyframes drift {
    from { transform: scale(1.02) translate3d(-1.2%, -0.6%, 0); }
    to { transform: scale(1.09) translate3d(1.4%, 1%, 0); }
}
.scanlines {
    position: fixed; inset: 0; z-index: -1; pointer-events: none;
    background:
        linear-gradient(180deg, rgba(3, 7, 12, .55), rgba(3, 7, 12, .82)),
        repeating-linear-gradient(180deg, rgba(150, 220, 255, .035) 0 1px, transparent 1px 3px);
}
.frame {
    width: min(1240px, 100% - 48px);
    margin: 0 auto;
    padding: 36px 0 28px;
    display: grid;
    grid-template-columns: 232px minmax(0, 1fr);
    gap: 34px;
}
aside { position: sticky; top: 36px; align-self: start; }
.brand { display: flex; gap: 12px; align-items: center; text-decoration: none; margin-bottom: 34px; }
.brand img { width: 52px; height: 52px; filter: drop-shadow(0 0 12px rgba(90, 200, 232, .45)); }
.brand span { font-family: "Bahnschrift", "Segoe UI", sans-serif; font-size: 21px; font-weight: 700; letter-spacing: .18em; color: #e9f3fa; line-height: 1; }
.brand em { display: block; margin-top: 7px; font-style: normal; font-size: 8px; letter-spacing: .42em; color: var(--dim); }
nav { display: flex; flex-direction: column; gap: 4px; }
nav a {
    display: flex; align-items: center; gap: 10px;
    color: var(--dim); text-decoration: none;
    padding: 11px 12px;
    border-left: 2px solid transparent;
    letter-spacing: .2em; font-size: 11px; font-weight: 600;
    transition: color .15s, background .15s, border-color .15s;
}
nav a b { width: 5px; height: 5px; background: currentColor; transform: rotate(45deg); opacity: .5; }
nav a:hover { color: var(--text); background: rgba(80, 170, 220, .06); }
nav a.active { color: var(--cyan); border-left-color: var(--cyan); background: linear-gradient(90deg, rgba(88, 200, 232, .13), transparent 70%); }
nav a.active b { opacity: 1; }
.side-note { margin-top: 40px; border-top: 1px solid var(--line); padding-top: 16px; }
.side-note p { margin: 0 0 6px; font-size: 9px; letter-spacing: .28em; color: var(--dim); }
.side-note code { font-size: 10px; color: #89a4b8; word-break: break-all; }

main { min-width: 0; }
header { margin-bottom: 26px; }
.kicker { margin: 0 0 6px; font-size: 9px; letter-spacing: .38em; color: var(--amber); }
h1 { margin: 0; font-family: "Bahnschrift", "Segoe UI", sans-serif; font-size: clamp(28px, 4vw, 44px); font-weight: 600; letter-spacing: .04em; color: #edf6fb; line-height: 1.05; }
.sub { margin: 10px 0 0; max-width: 60ch; color: var(--dim); }
h2 { margin: 0 0 16px; font-size: 11px; letter-spacing: .3em; color: var(--cyan); font-weight: 600; }
h3 { margin: 0; font-size: 15px; letter-spacing: .04em; color: #e5eff6; }

.launchbar {
    display: flex; justify-content: space-between; align-items: center; gap: 20px;
    background: linear-gradient(100deg, rgba(88, 200, 232, .12), rgba(9, 17, 26, .9) 55%);
    border: 1px solid var(--line-hot);
    padding: 18px 22px;
    margin-bottom: 18px;
    clip-path: polygon(0 0, calc(100% - 18px) 0, 100% 18px, 100% 100%, 18px 100%, 0 calc(100% - 18px));
}
.modname { margin: 0; font-size: 20px; letter-spacing: .05em; color: #eef7fc; }
button, .link {
    font: inherit; cursor: pointer;
    border: 1px solid var(--line-hot);
    background: rgba(20, 38, 54, .8);
    color: #dcebf5;
    padding: 9px 18px;
    letter-spacing: .14em;
    font-size: 11px;
    font-weight: 600;
    text-decoration: none;
    transition: background .15s, border-color .15s, color .15s;
}
button:hover, .link:hover { background: rgba(40, 84, 112, .85); border-color: var(--cyan); color: #fff; }
button.launch {
    background: linear-gradient(180deg, #e8b45a, #c98b2d);
    border-color: #f0c877; color: #1a1206;
    padding: 13px 34px; font-size: 13px; letter-spacing: .24em;
    box-shadow: 0 0 24px rgba(232, 180, 90, .25);
}
button.launch:hover { background: linear-gradient(180deg, #f2c470, #d79a3b); }
button.ghost { background: transparent; }
button.danger { border-color: rgba(224, 108, 108, .5); color: #f0b4b4; }
button.danger:hover { background: rgba(90, 24, 24, .6); border-color: var(--red); }

.panel {
    position: relative;
    background: var(--panel);
    border: 1px solid var(--line);
    padding: 22px 24px;
    margin-bottom: 16px;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, .04), 0 18px 40px rgba(0, 0, 0, .25);
    clip-path: polygon(0 0, calc(100% - 14px) 0, 100% 14px, 100% 100%, 0 100%);
}
.panel::before {
    content: ""; position: absolute; left: 0; top: 0; width: 54px; height: 1px; background: var(--cyan); opacity: .7;
}
.row { display: grid; grid-template-columns: 190px minmax(0, 1fr); align-items: center; gap: 18px; min-height: 40px; }
.row > label:first-child { color: var(--dim); font-size: 12px; letter-spacing: .06em; }
.choices, .pair { display: flex; align-items: center; gap: 18px; flex-wrap: wrap; }
.pair input[type=number] { width: 104px; }
.x, .unit { color: var(--dim); font-size: 12px; }
input[type=text], input[type=number], select {
    font: inherit; color: #e6f1f8; background: rgba(4, 10, 16, .75);
    border: 1px solid var(--line); padding: 8px 10px; border-radius: 0;
    min-width: 0;
}
input[type=text] { width: 100%; }
input:focus, select:focus { outline: 1px solid var(--cyan); outline-offset: 1px; border-color: var(--cyan); }
.radio { display: inline-flex; align-items: center; gap: 7px; color: var(--text); cursor: pointer; }
.radio input { accent-color: var(--cyan); }

.toggle { display: flex; align-items: center; gap: 11px; margin: 9px 0; cursor: pointer; color: var(--text); }
.toggle input { position: absolute; opacity: 0; pointer-events: none; }
.toggle i {
    flex: 0 0 40px; height: 22px; border: 1px solid rgba(111, 170, 205, .55);
    background: #0a141d; position: relative; transition: border-color .15s, background .15s;
    box-shadow: inset 0 0 10px rgba(0, 0, 0, .6);
}
.toggle i::after {
    content: ""; position: absolute; top: 2px; left: 2px; width: 16px; height: 16px;
    background: #5d7486; transition: transform .15s, background .15s;
}
.toggle input:checked + i { border-color: var(--cyan); background: rgba(30, 90, 115, .45); }
.toggle input:checked + i::after { transform: translateX(18px); background: var(--cyan); box-shadow: 0 0 10px rgba(88, 200, 232, .6); }
.toggle span { display: flex; flex-direction: column; }
.toggle em { font-style: normal; color: var(--dim); font-size: 11px; }
.toggle.compact { margin: 0; }
.hint { margin: 0 0 14px; color: var(--dim); font-size: 12px; }
.empty { margin: 18px 0 4px; color: var(--dim); font-style: italic; }

.notice, .errors {
    border: 1px solid rgba(121, 214, 154, .35);
    background: rgba(18, 46, 28, .55);
    color: #bfe8cd; padding: 11px 14px; margin-bottom: 16px;
}
.errors { border-color: rgba(224, 108, 108, .4); background: rgba(52, 18, 18, .55); color: #f0c2c2; }
.errors strong { display: block; letter-spacing: .2em; font-size: 10px; margin-bottom: 4px; }
.errors ul { margin: 0; padding-left: 18px; }

.modrow {
    display: flex; justify-content: space-between; align-items: center; gap: 16px;
    padding: 13px 2px; border-top: 1px solid rgba(86, 164, 214, .16);
}
.modrow:first-of-type { border-top: 0; }
.modrow.base { opacity: .95; }
.modrow .muted, .muted { margin: 2px 0 0; color: var(--dim); font-size: 11px; word-break: break-all; }
.modactions { display: flex; align-items: center; gap: 8px; }
.chip { font-size: 9px; letter-spacing: .22em; padding: 4px 8px; border: 1px solid var(--line); color: var(--dim); }
.chip.on { color: var(--green); border-color: rgba(121, 214, 154, .5); background: rgba(30, 70, 44, .35); }

.catalog { display: grid; grid-template-columns: repeat(auto-fill, minmax(270px, 1fr)); gap: 12px; }
.modcard {
    border: 1px solid var(--line); background: var(--panel-2);
    padding: 16px; display: flex; flex-direction: column; gap: 10px;
    min-height: 168px;
}
.modcard p { margin: 0; color: var(--dim); font-size: 12px; flex: 1; }
.modcard p.format { flex: 0; color: #6f8699; font-size: 10px; letter-spacing: .14em; text-transform: uppercase; border-top: 1px solid rgba(86,164,214,.16); padding-top: 8px; }
.modcard-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 10px; }
.modcard-actions { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
.link { background: transparent; border-color: transparent; color: var(--cyan); padding: 6px 0; }
.link:hover { background: transparent; color: #9fe4fa; }

.inline-form { display: grid; gap: 8px; }
.inline-form .row { min-height: 36px; }
.inline-form button { justify-self: start; margin-top: 6px; }

.dirrow {
    display: flex; align-items: flex-start; gap: 12px; padding: 10px 2px;
    border-top: 1px solid rgba(86, 164, 214, .14); cursor: pointer;
}
.dirrow:first-of-type { border-top: 0; }
.dirrow input[type=checkbox] { margin-top: 4px; accent-color: var(--cyan); }
.dirrow b { display: block; color: #dcebf5; font-size: 13px; font-weight: 600; }
.dirrow em { display: block; color: var(--dim); font-size: 10px; font-style: normal; word-break: break-all; }
ul.plain { margin: 0; padding-left: 18px; color: var(--dim); }
ul.plain li { margin: 4px 0; }
.paths { margin-top: 22px; border-top: 1px solid var(--line); padding-top: 14px; }
.paths p { display: flex; gap: 12px; margin: 5px 0; font-size: 11px; }
.paths span { flex: 0 0 58px; color: var(--amber); letter-spacing: .18em; }
.paths code { color: var(--dim); word-break: break-all; }
footer { margin-top: 30px; padding-top: 14px; border-top: 1px solid rgba(86, 164, 214, .14); color: #5e7487; font-size: 10px; display: flex; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
footer p { margin: 0; }

@media (max-width: 880px) {
    .frame { grid-template-columns: 1fr; width: min(100% - 28px, 720px); padding-top: 22px; gap: 20px; }
    aside { position: static; display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
    .brand { margin: 0; }
    .brand img { width: 40px; height: 40px; }
    nav { flex-direction: row; flex-wrap: wrap; }
    nav a { border-left: 0; border-bottom: 2px solid transparent; padding: 8px 10px; }
    nav a.active { border-bottom-color: var(--cyan); background: none; }
    .side-note { display: none; }
    .row { grid-template-columns: 1fr; gap: 6px; }
    .launchbar { flex-direction: column; align-items: stretch; }
    button.launch { width: 100%; }
}
"#;
