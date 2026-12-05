use std::path::{Path, PathBuf};

use deusexe_core::cli::{ENV_GAME_NAME, ENV_LOCAL_DATA, Options};
use deusexe_core::dxvk;
use deusexe_core::ini::Ini;
use deusexe_core::paths::GamePaths;
use deusexe_core::settings::{DEFAULT_RES, MAX_GUI_SCALE, Settings};
use deusexe_platform::{self as platform, Install};
use serde::Deserialize;
use topcoat::context::{Cx, context};
use topcoat::router::content::Form;
use topcoat::router::{Router, page};
use topcoat::view::{View, view};

struct LauncherState {
    paths: GamePaths,
    install: Option<Install>,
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

    let router = Router::builder()
        .with(LauncherState { paths, install })
        .page(home)
        .page(save)
        .build();

    topcoat::start(router).await.unwrap();
}

#[page("/")]
async fn home(cx: &Cx) -> topcoat::Result<impl View> {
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
    page(
        cx,
        settings,
        &state.paths,
        state.install.as_ref(),
        notice,
        Vec::new(),
    )
    .await
}

#[page(POST "/save")]
async fn save(cx: &Cx, Form(form): Form<FormData>) -> topcoat::Result<impl View> {
    let state = context::<LauncherState>(cx);
    let paths = &state.paths;

    match form.into_settings() {
        Ok(settings) => {
            persist(paths, &settings)?;
            page(
                cx,
                settings,
                paths,
                state.install.as_ref(),
                "Settings saved.".into(),
                Vec::new(),
            )
            .await
        }
        Err(errors) => {
            page(
                cx,
                load_settings(paths),
                paths,
                state.install.as_ref(),
                String::new(),
                errors,
            )
            .await
        }
    }
}

async fn page(
    cx: &Cx,
    s: Settings,
    paths: &GamePaths,
    install: Option<&Install>,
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
    let data_dir = paths.data_dir_or_game_root().display().to_string();
    let system_ini = paths.system_ini.display().to_string();
    let has_dxvk = paths.system_dir.join("dxvk.conf").exists();

    let game_exe = install
        .map(|i| i.executable.display().to_string())
        .unwrap_or_default();

    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <title>"Deus Exe"</title>
                <style>(STYLE)</style>
            </head>
            <body>
                <main>
                    <header>
                        <h1>"Deus Exe"</h1>
                        <p class="sub">"Rust rewrite"</p>
                    </header>

                    if !notice.is_empty() {
                        <p class="notice">(notice)</p>
                    }
                    if !errors.is_empty() {
                        <div class="errors">
                            <p>"Not saved:"</p>
                            <ul>
                                for e in &errors {
                                    <li>(e)</li>
                                }
                            </ul>
                        </div>
                    }

                    <form method="post" action="/save">
                        <fieldset>
                            <legend>"Display"</legend>
                            <div class="row">
                                <label>"Mode"</label>
                                <div class="choices">
                                    <label><input type="radio" name="mode" value="borderless" checked=(mode == "borderless")> "Borderless"</label>
                                    <label><input type="radio" name="mode" value="fullscreen" checked=(mode == "fullscreen")> "Fullscreen"</label>
                                    <label><input type="radio" name="mode" value="windowed" checked=(mode == "windowed")> "Windowed"</label>
                                </div>
                            </div>
                            <div class="row">
                                <label></label>
                                <label class="check"><input type="checkbox" name="borderless_all_monitors" checked=(s.borderless_all_monitors)> "Borderless across all monitors"</label>
                            </div>
                            <div class="row">
                                <label>"Resolution"</label>
                                <div class="pair">
                                    <input type="number" name="res_x" min="1" max="16384" value=(s.res_x)>
                                    <span>"x"</span>
                                    <input type="number" name="res_y" min="1" max="16384" value=(s.res_y)>
                                </div>
                            </div>
                            <div class="row">
                                <label>"Colour depth"</label>
                                <div class="choices">
                                    <label><input type="radio" name="bit_depth" value="16" checked=(s.bit_depth == 16)> "16-bit"</label>
                                    <label><input type="radio" name="bit_depth" value="32" checked=(s.bit_depth == 32)> "32-bit"</label>
                                </div>
                            </div>
                            <div class="row">
                                <label>"Field of view"</label>
                                <div class="pair">
                                    <label class="check"><input type="checkbox" name="auto_fov" checked=(s.auto_fov)> "Auto"</label>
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
                                <input type="text" name="renderer" value=(s.renderer)>
                            </div>
                            <div class="row">
                                <label></label>
                                <label class="check"><input type="checkbox" name="detail_textures" checked=(s.detail_textures)> "Detail textures"</label>
                            </div>
                        </fieldset>

                        <fieldset>
                            <legend>"Fixes"</legend>
                            <label class="check"><input type="checkbox" name="raw_input" checked=(s.raw_input)> "Raw mouse input (no acceleration)"</label>
                            <label class="check"><input type="checkbox" name="subtitle_fix" checked=(s.subtitle_fix)> "Subtitle fix for wide screens"</label>
                            <label class="check"><input type="checkbox" name="single_cpu" checked=(s.single_cpu)> "Run on a single CPU core"</label>
                            <label class="check"><input type="checkbox" name="verbose_logging" checked=(s.verbose_logging)> "Verbose logging"</label>
                        </fieldset>

                        <fieldset>
                            <legend>"Audio and timing"</legend>
                            <label class="check"><input type="checkbox" name="direct_sound" checked=(s.direct_sound)> "DirectSound"</label>
                            <div class="row">
                                <label>"Audio latency"</label>
                                <div class="pair">
                                    <input type="number" name="audio_latency" min="0" max="1000" value=(s.audio_latency)>
                                    <span>"ms"</span>
                                </div>
                            </div>
                            <div class="row">
                                <label>"FPS limit"</label>
                                <div class="pair">
                                    <input type="number" name="fps_limit" min="0" max="1000" value=(s.fps_limit)>
                                    <span>"0 = unlimited"</span>
                                </div>
                            </div>
                        </fieldset>

                        <button type="submit">"Save"</button>
                    </form>


                    <footer>
                        if !game_exe.is_empty() {
                            <p>"Game: " <code>(game_exe)</code></p>
                        }
                        <p>"Config: " <code>(system_ini)</code></p>
                        <p>"Data: " <code>(data_dir)</code></p>
                        if has_dxvk {
                            <p>"dxvk.conf will be kept in sync with the FPS limit."</p>
                        }
                    </footer>
                </main>
            </body>
        </html>
    })
}

const STYLE: &str = "
:root { color-scheme: dark; }
* { box-sizing: border-box; }
body { margin: 0; font: 15px/1.5 system-ui, sans-serif; background: #14161a; color: #e6e6e6; }
main { max-width: 680px; margin: 0 auto; padding: 32px 20px 64px; }
header h1 { margin: 0; font-size: 26px; letter-spacing: .02em; }
header .sub { margin: 2px 0 24px; color: #8b93a1; font-size: 13px; }
fieldset { border: 1px solid #2a2f38; border-radius: 8px; padding: 16px 18px; margin: 0 0 16px; }
legend { padding: 0 6px; color: #9aa3b2; font-size: 12px; text-transform: uppercase; letter-spacing: .08em; }
.row { display: grid; grid-template-columns: 150px 1fr; align-items: center; gap: 12px; min-height: 34px; }
label { color: #c7ccd4; }
.choices, .pair { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; }
.pair input[type=number] { width: 96px; }
.check { display: flex; gap: 8px; align-items: center; margin: 6px 0; }
input[type=text] { width: 100%; }
input, select, button { font: inherit; color: #e6e6e6; background: #1c2027; border: 1px solid #333a45; border-radius: 6px; padding: 6px 8px; }
input:focus, select:focus { outline: 2px solid #4d7cff; outline-offset: 1px; }
input[type=checkbox], input[type=radio] { accent-color: #4d7cff; }
button { margin-top: 8px; padding: 9px 22px; background: #3b63d9; border-color: #3b63d9; cursor: pointer; font-weight: 600; }
button:hover { background: #4d7cff; }
.notice { background: #1d2a1c; border: 1px solid #35502f; color: #b9ddaa; padding: 10px 12px; border-radius: 6px; }
.errors { background: #2a1a1a; border: 1px solid #5a2f2f; color: #f0b3b3; padding: 10px 12px; border-radius: 6px; margin-bottom: 12px; }
.errors ul { margin: 6px 0 0; padding-left: 20px; }
footer { margin-top: 28px; color: #78808d; font-size: 12px; overflow-wrap: anywhere; }
code { color: #9aa3b2; }
";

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
struct FormData {
    mode: String,
    borderless_all_monitors: Option<String>,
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
}

impl FormData {
    fn into_settings(&self) -> Result<Settings, Vec<String>> {
        let mut errors = Vec::new();

        let mode = match self.mode.as_str() {
            "borderless" | "fullscreen" | "windowed" => self.mode.as_str(),
            _ => {
                errors.push("Unknown display mode.".into());
                "borderless"
            }
        };

        let res_x = parse_u32(&self.res_x, "Horizontal resolution", 1, 16384, &mut errors);
        let res_y = parse_u32(&self.res_y, "Vertical resolution", 1, 16384, &mut errors);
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
