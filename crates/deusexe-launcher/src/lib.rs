mod app;
mod avatar;
mod config;
mod devtools;
mod display_fix;
mod dxsave;
mod engines;
mod frame;
mod fx;
mod install_check;
mod intro;
mod job;
mod launch;
mod launchfx;
mod links;
mod model;
mod multiplayer;
mod patches;
mod pathfield;
mod plan;
mod rain;
mod recovery;
mod save;
mod selfupdate;
mod shots;
mod tabs;
mod theme;
mod tray;
mod widgets;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use deusexe_core::cli::{ENV_GAME_NAME, ENV_LOCAL_DATA, Options};
use deusexe_core::datadirs;
use deusexe_core::dxvk;
use deusexe_core::ini::Ini;
use deusexe_core::paths::GamePaths;
use deusexe_core::renderers::{self, Renderer};
use deusexe_core::settings::{MAX_GUI_SCALE, Settings};
use deusexe_modkit::{
    catalog, download, engine as engine_store, mods as modkit, mods::InstalledMod,
    patch as patch_store,
};
use deusexe_platform::{self as platform, Install};
use eframe::egui::{
    self, Align, Color32, FontId, Layout, RichText, Stroke, TextureHandle, TextureOptions, Ui,
};
use model::Mesh;

// Shared by every module through `use crate::*`.
use app::*;
use avatar::Avatar;
use config::*;
use engines::EngineDef;
use install_check::missing_files;
use job::*;
use launch::*;
use pathfield::*;
use plan::*;
use rain::Rain;
use recovery::*;
use shots::ShotsState;
use theme::*;
use widgets::*;

const ICON: &[u8] = include_bytes!("../assets/icon.png");
const LOGO_JSON: &str = include_str!("../assets/dxlogo/geometry.json");
const PLAYER_MALE_JSON: &str = include_str!("../assets/player/male.json");
const PLAYER_MALE_ATLAS: &[u8] = include_bytes!("../assets/player/male_atlas.png");
const PLAYER_FEMALE_JSON: &str = include_str!("../assets/player/female.json");
const PLAYER_FEMALE_ATLAS: &[u8] = include_bytes!("../assets/player/female_atlas.png");
const CHAKRA: &[u8] = include_bytes!("../assets/fonts/ChakraPetch-Medium.ttf");
const ORBITRON: &[u8] = include_bytes!("../assets/fonts/Orbitron[wght].ttf");

/// `--print-command [--safe] [--mod=<name>]`: shows what a launch would run.
fn print_command(args: &[String]) -> i32 {
    let config = launcher_ini();
    let install = load_saved_game_dir(&config)
        .and_then(|dir| platform::Install::open(&dir))
        .or_else(|| platform::discover(None));
    let Some(install) = install else {
        eprintln!("No Deus Ex install found.");
        return 1;
    };
    let active = args
        .iter()
        .find_map(|a| a.strip_prefix("--mod="))
        .unwrap_or("");
    let safe = args.iter().any(|a| a == "--safe");
    let steam = platform::steam_executable();
    let steam_install = platform::is_steam_install(&install);
    let settings = Settings {
        active_mod: active.to_owned(),
        ..Settings::default()
    };
    let plan = plan_launch(
        &install,
        &settings,
        safe,
        steam.as_deref(),
        steam_install,
        None,
    );
    println!("{}", plan.display());
    for file in missing_files(&install.game_root) {
        eprintln!("missing: {file}");
    }
    0
}

pub fn run_ui() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--print-command") {
        return print_command(&args);
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(WINDOW_SIZE)
        .with_resizable(false)
        .with_maximize_button(false)
        .with_icon(eframe::icon_data::from_png_bytes(ICON).unwrap_or_default());
    if let Some((w, h)) = desktop_size()
        && w as f32 > WINDOW_SIZE[0]
        && h as f32 > WINDOW_SIZE[1]
    {
        viewport = viewport.with_position(egui::pos2(
            (w as f32 - WINDOW_SIZE[0]) * 0.5,
            (h as f32 - WINDOW_SIZE[1]) * 0.5,
        ));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    match eframe::run_native(
        "Deus Exe",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    ) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
