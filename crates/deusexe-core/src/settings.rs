//! The settings the launcher and the game share, and their INI mapping.

use crate::fov::DEFAULT_FOV;
use crate::ini::Ini;

pub const PROJECT: &str = "DeusExe";
pub const WINDRV: &str = "WinDrv.WindowsClient";
pub const PLAYER_PAWN: &str = "Engine.PlayerPawn";
pub const ENGINE: &str = "Engine.Engine";
pub const GALAXY: &str = "Galaxy.GalaxyAudioSubsystem";
pub const DEFAULT_RENDERER: &str = "OpenGLDrv.OpenGLRenderDevice";
pub const MAX_GUI_SCALE: u8 = 5;
pub const DEFAULT_FPS_LIMIT: i32 = 120;
pub const DEFAULT_LATENCY: i32 = 40;
pub const DEFAULT_RES: (u32, u32) = (1024, 768);

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub borderless: bool,
    pub borderless_all_monitors: bool,
    pub fullscreen: bool,
    pub res_x: u32,
    pub res_y: u32,
    pub bit_depth: u16,
    pub auto_fov: bool,
    pub fov: f32,
    pub gui_scale: u8,
    pub subtitle_fix: bool,
    pub renderer: String,
    pub detail_textures: bool,
    pub raw_input: bool,
    pub direct_sound: bool,
    pub audio_latency: i32,
    pub fps_limit: i32,
    pub single_cpu: bool,
    pub verbose_logging: bool,
    /// Folder name passed as `-gamename`, empty for the base game.
    pub active_mod: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            borderless: false,
            borderless_all_monitors: false,
            fullscreen: true,
            res_x: DEFAULT_RES.0,
            res_y: DEFAULT_RES.1,
            bit_depth: 32,
            auto_fov: true,
            fov: DEFAULT_FOV,
            gui_scale: 1,
            subtitle_fix: false,
            renderer: DEFAULT_RENDERER.into(),
            detail_textures: true,
            raw_input: true,
            direct_sound: false,
            audio_latency: DEFAULT_LATENCY,
            fps_limit: DEFAULT_FPS_LIMIT,
            single_cpu: false,
            verbose_logging: false,
            active_mod: String::new(),
        }
    }
}

impl Settings {
    pub fn load(system: &Ini, user: &Ini) -> Self {
        let d = Settings::default();
        let borderless = system
            .get_bool(PROJECT, "BorderlessFullscreenWindow")
            .unwrap_or(false);
        let fullscreen = if borderless {
            false
        } else {
            system
                .get_bool(WINDRV, "StartupFullscreen")
                .unwrap_or(d.fullscreen)
        };

        let (res_suffix_x, res_suffix_y) = if fullscreen {
            ("FullscreenViewportX", "FullscreenViewportY")
        } else {
            ("WindowedViewportX", "WindowedViewportY")
        };
        let res_x = positive_u32(system.get_int(WINDRV, res_suffix_x)).unwrap_or(DEFAULT_RES.0);
        let res_y = positive_u32(system.get_int(WINDRV, res_suffix_y)).unwrap_or(DEFAULT_RES.1);

        let bit_depth = match system.get_int(WINDRV, "FullscreenColorBits") {
            Some(16) => 16,
            _ => 32,
        };

        let renderer = system
            .get(ENGINE, "GameRenderDevice")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_RENDERER)
            .to_owned();

        Self {
            borderless,
            borderless_all_monitors: system
                .get_bool(PROJECT, "BorderlessFullscreenWindowAllMonitors")
                .unwrap_or(d.borderless_all_monitors),
            fullscreen,
            res_x,
            res_y,
            bit_depth,
            auto_fov: system.get_bool(PROJECT, "UseAutoFOV").unwrap_or(d.auto_fov),
            fov: user
                .get_float(PLAYER_PAWN, "DesiredFOV")
                .filter(|f| f.is_finite())
                .unwrap_or(DEFAULT_FOV),
            gui_scale: clamp_gui_scale(system.get_int(PROJECT, "GUIScalingFix").unwrap_or(1)),
            subtitle_fix: system
                .get_bool(PROJECT, "SubtitleFix")
                .unwrap_or(d.subtitle_fix),
            detail_textures: system
                .get_bool(&renderer, "DetailTextures")
                .unwrap_or(d.detail_textures),
            renderer,
            raw_input: system.get_bool(PROJECT, "RawInput").unwrap_or(d.raw_input),
            direct_sound: system
                .get_bool(GALAXY, "UseDirectSound")
                .unwrap_or(d.direct_sound),
            audio_latency: i32_value(system.get_int(GALAXY, "Latency")).unwrap_or(DEFAULT_LATENCY),
            fps_limit: i32_value(system.get_int(PROJECT, "FPSLimit"))
                .unwrap_or(DEFAULT_FPS_LIMIT)
                .max(0),
            single_cpu: system
                .get_bool(PROJECT, "UseSingleCPU")
                .unwrap_or(d.single_cpu),
            verbose_logging: system
                .get_bool(PROJECT, "VerboseLogging")
                .unwrap_or(d.verbose_logging),
            active_mod: system
                .get(PROJECT, "ActiveMod")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or_default()
                .to_owned(),
        }
    }

    /// Writes the fields the configuration dialog owns, leaving unrelated
    /// sections and every comment untouched.
    pub fn save(&self, system: &mut Ini, user: &mut Ini) {
        system.set_int(
            PROJECT,
            "GUIScalingFix",
            if self.gui_scale == 0 {
                0
            } else {
                self.gui_scale.min(MAX_GUI_SCALE) as i64
            },
        );
        system.set_bool(PROJECT, "SubtitleFix", self.subtitle_fix);
        system.set_int(WINDRV, "FullscreenColorBits", self.bit_depth as i64);
        system.set_int(WINDRV, "WindowedColorBits", self.bit_depth as i64);

        for (key, value) in [
            ("FullscreenViewportX", self.res_x),
            ("WindowedViewportX", self.res_x),
            ("FullscreenViewportY", self.res_y),
            ("WindowedViewportY", self.res_y),
        ] {
            system.set_int(WINDRV, key, value as i64);
        }

        system.set_bool(PROJECT, "UseAutoFOV", self.auto_fov);
        if !self.auto_fov {
            user.set(PLAYER_PAWN, "DesiredFOV", &format_fov(self.fov));
            user.set(PLAYER_PAWN, "DefaultFOV", &format_fov(self.fov));
        }

        system.set_bool(PROJECT, "RawInput", self.raw_input);
        system.set_bool(GALAXY, "UseDirectSound", self.direct_sound);
        system.set_int(GALAXY, "Latency", self.audio_latency as i64);
        system.set_bool(PROJECT, "BorderlessFullscreenWindow", self.borderless);
        system.set_bool(
            PROJECT,
            "BorderlessFullscreenWindowAllMonitors",
            self.borderless_all_monitors,
        );
        system.set_bool(WINDRV, "StartupFullscreen", self.fullscreen);
        system.set_int(PROJECT, "FPSLimit", self.fps_limit.max(0) as i64);
        system.set_bool(PROJECT, "UseSingleCPU", self.single_cpu);
        system.set_bool(PROJECT, "VerboseLogging", self.verbose_logging);
        system.set(PROJECT, "ActiveMod", self.active_mod.trim());

        if !self.renderer.trim().is_empty() {
            let r = self.renderer.trim();
            system.set(ENGINE, "GameRenderDevice", r);
            // Stock D3DDrv (DX7) fails windowed/fallback init (`Assertion failed: RenDev`); keep SoftDrv as its fallback.
            let win_r = if r.eq_ignore_ascii_case("D3DDrv.D3DRenderDevice") {
                "SoftDrv.SoftwareRenderDevice"
            } else {
                r
            };
            system.set(ENGINE, "WindowedRenderDevice", win_r);
            system.set_bool(r, "DetailTextures", self.detail_textures);
        }
    }
}

fn format_fov(fov: f32) -> String {
    let rounded = (fov * 1000.0).round() / 1000.0;
    format!("{rounded}")
}

fn positive_u32(value: Option<i64>) -> Option<u32> {
    value
        .filter(|v| *v > 0 && *v <= u32::MAX as i64)
        .map(|v| v as u32)
}

fn i32_value(value: Option<i64>) -> Option<i32> {
    value.and_then(|v| i32::try_from(v).ok())
}

pub fn clamp_gui_scale(value: i64) -> u8 {
    value.clamp(0, MAX_GUI_SCALE as i64) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_original_dialog() {
        let s = Settings::load(&Ini::default(), &Ini::default());
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn save_then_load_round_trips() {
        let s = Settings {
            borderless: false,
            fullscreen: true,
            res_x: 1920,
            res_y: 1080,
            bit_depth: 16,
            auto_fov: false,
            fov: 106.3,
            gui_scale: 3,
            subtitle_fix: true,
            renderer: "D3DDrv.D3DRenderDevice".into(),
            detail_textures: false,
            raw_input: false,
            direct_sound: true,
            audio_latency: 60,
            fps_limit: 240,
            single_cpu: true,
            verbose_logging: true,
            borderless_all_monitors: true,
            active_mod: "GMDX".into(),
        };
        let mut system = Ini::default();
        let mut user = Ini::default();
        s.save(&mut system, &mut user);
        assert_eq!(
            system.get(ENGINE, "WindowedRenderDevice"),
            Some("SoftDrv.SoftwareRenderDevice")
        );
        assert_eq!(system.get_int(WINDRV, "WindowedColorBits"), Some(16));
        let loaded = Settings::load(&system, &user);
        assert_eq!(loaded, s);
    }

    #[test]
    fn clamps_out_of_range_values() {
        let mut system = Ini::default();
        system.set_int(PROJECT, "GUIScalingFix", 99);
        system.set_int(PROJECT, "FPSLimit", -5);
        let s = Settings::load(&system, &Ini::default());
        assert_eq!(s.gui_scale, MAX_GUI_SCALE);
        assert_eq!(s.fps_limit, 0);
    }

    #[test]
    fn resolution_mode_selects_the_matching_keys() {
        let mut system = Ini::default();
        system.set_bool(PROJECT, "BorderlessFullscreenWindow", false);
        system.set_bool(WINDRV, "StartupFullscreen", true);
        system.set_int(WINDRV, "FullscreenViewportX", 2560);
        system.set_int(WINDRV, "FullscreenViewportY", 1440);
        system.set_int(WINDRV, "WindowedViewportX", 800);
        system.set_int(WINDRV, "WindowedViewportY", 600);
        let s = Settings::load(&system, &Ini::default());
        assert_eq!((s.res_x, s.res_y), (2560, 1440));
    }

    #[test]
    fn auto_fov_does_not_touch_user_ini() {
        let mut system = Ini::default();
        let mut user = Ini::default();
        user.set(PLAYER_PAWN, "DesiredFOV", "90");
        let s = Settings::load(&system, &user);
        s.save(&mut system, &mut user);
        assert_eq!(user.get(PLAYER_PAWN, "DesiredFOV"), Some("90"));
    }
}
