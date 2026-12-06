//! Fixes and patches for the game, each tied to the engines it works on.
//! A patch can only be installed or opened while a compatible engine is the
//! active one; the rest stay listed so people can see why.

use crate::engines::ORIGINAL;

pub(crate) enum Source {
    /// A zip on a GitHub release, unpacked into `dest` under the game folder
    /// with every replaced file backed up.
    Release {
        repo: &'static str,
        asset_ok: fn(&str) -> bool,
        prerelease: bool,
        dest: &'static str,
    },
    /// A fixed zip outside GitHub, pinned by checksum; only `folder/` inside
    /// it goes into `dest`.
    Zip {
        page: &'static str,
        url: &'static str,
        sha256: &'static str,
        version: &'static str,
        folder: &'static str,
        dest: &'static str,
    },
    /// Installed by hand from this page.
    Page(&'static str),
}

pub(crate) struct PatchDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    pub blurb: &'static str,
    /// Engine ids this patch is known to work on.
    pub engines: &'static [&'static str],
    pub source: Source,
}

fn lower(name: &str) -> String {
    name.to_ascii_lowercase()
}

pub(crate) const PATCHES: &[PatchDef] = &[
    PatchDef {
        id: "deusexemodern",
        name: "Deus Exe Modern",
        kind: "executable",
        blurb: "Replacement DeusEx.exe: FOV choices, UI scaling fix, subtitle fix for wide screens, new frame limiter.",
        engines: &[ORIGINAL],
        source: Source::Release {
            repo: "theastropath/DeusExeModern",
            asset_ok: |n| lower(n) == "deusexemodern.zip",
            prerelease: false,
            dest: "System",
        },
    },
    PatchDef {
        id: "dxcontroller",
        name: "DXController",
        kind: "gamepad",
        blurb: "Full gamepad support with weapon and augmentation wheels. Replaces DeusEx.exe and DeusEx.u.",
        engines: &[ORIGINAL],
        source: Source::Release {
            repo: "dsgls/DXController",
            asset_ok: |n| {
                let n = lower(n);
                n.starts_with("dxcontroller") && n.ends_with(".zip")
            },
            prerelease: false,
            dest: "System",
        },
    },
    PatchDef {
        id: "echelon",
        name: "Echelon Renderer",
        kind: "renderer",
        blurb: "Fixed-function renderer built for NVIDIA RTX Remix. Needs the Remix runtime installed separately.",
        engines: &[ORIGINAL],
        source: Source::Release {
            repo: "onnoj/DeusExEchelonRenderer",
            asset_ok: |n| {
                let n = lower(n);
                n.ends_with(".zip") && !n.contains("devtools")
            },
            prerelease: false,
            dest: "System",
        },
    },
    PatchDef {
        id: "d3d9rtx",
        name: "Direct3D 9 renderer",
        kind: "renderer",
        blurb: "A Direct3D 9 renderer for 1112fm, built for RTX Remix but a plain DX9 renderer without it. Choose it under Renderer after installing.",
        engines: &[ORIGINAL],
        source: Source::Release {
            repo: "mmdanggg2/D3D9DrvRTX",
            asset_ok: |n| {
                let n = lower(n);
                n.starts_with("d3d9drvrtx-deusex-") && n.ends_with(".zip")
            },
            prerelease: false,
            dest: "System",
        },
    },
    PatchDef {
        id: "d3d10",
        name: "Kentie D3D10 renderer",
        kind: "renderer",
        blurb: "Direct3D 10 renderer that adjusts FOV for wide and multi-monitor setups. Needs the Visual C++ 2010 x86 and DirectX runtimes from Microsoft (links on its page). Choose it under Renderer after installing.",
        engines: &[ORIGINAL],
        source: Source::Zip {
            page: "https://kentie.net/article/d3d10drv/",
            url: "https://kentie.net/article/d3d10drv/files/d3d10drv-v29.zip",
            sha256: "1bd1973a477dcb4f07b07823503e083b7f519964ddeed940f9988a1334615f56",
            version: "v29",
            folder: "DeusEx",
            dest: "System",
        },
    },
    PatchDef {
        id: "modernization",
        name: "Modernization Update",
        kind: "fix pack",
        blurb: "FOV up to 120, widescreen subtitle fix, a Direct3D 9 renderer and a crash fix for Vandenberg and the Tunnels.",
        engines: &[ORIGINAL],
        source: Source::Page("https://github.com/michaeljhkim/Deus-Ex-Modernization-Update"),
    },
    PatchDef {
        id: "communityupdate",
        name: "Community Update",
        kind: "fix pack",
        blurb: "Bundles the 1112fm patch, unofficial code fixes, the maps patch, Confix and Deus Exe.",
        engines: &[ORIGINAL],
        source: Source::Page("https://www.nexusmods.com/deusex/mods/60"),
    },
    PatchDef {
        id: "officialpatches",
        name: "Official patch and maps patch",
        kind: "official",
        blurb: "The final 1112fm patch and the DXM Labs maps patch, hosted on the Deus Ex Galaxy.",
        engines: &[ORIGINAL],
        source: Source::Page("https://dxgalaxy.org/downloads/"),
    },
    PatchDef {
        id: "resolutionfix",
        name: "Resolution and lighting fix",
        kind: "fix pack",
        blurb: "Resolution, pitch-dark environment and audio fixes for Windows and Linux.",
        engines: &[ORIGINAL],
        source: Source::Page(
            "https://github.com/silentgameplays/DeusEx-GOTY-Resolution-Fix-Windows",
        ),
    },
    PatchDef {
        id: "gamepadoverhaul",
        name: "Gamepad Overhaul",
        kind: "gamepad",
        blurb: "DualSense haptics, weapon wheels and modern pad layouts. Ships as an installer.",
        engines: &[ORIGINAL],
        source: Source::Page("https://github.com/kynoptic/dx-gamepad-overhaul/releases"),
    },
    PatchDef {
        id: "hanfling",
        name: "Hanfling OpenGL renderer",
        kind: "renderer",
        blurb: "Maintained OpenGL renderer build for 1112fm.",
        engines: &[ORIGINAL],
        source: Source::Page("https://coding.hanfling.de/launch/"),
    },
];

/// Whether `patch` works on the engine currently in use.
pub(crate) fn compatible(patch: &PatchDef, engine: &str) -> bool {
    patch.engines.contains(&engine)
}

impl Source {
    /// The game sub-folder this source installs into, when the launcher can
    /// install it (and so undo it).
    pub(crate) fn dest(&self) -> Option<&'static str> {
        match self {
            Source::Release { dest, .. } | Source::Zip { dest, .. } => Some(dest),
            Source::Page(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deusexe_modkit::github::valid_repo;

    #[test]
    fn every_patch_names_a_known_engine_and_a_valid_source() {
        for (i, p) in PATCHES.iter().enumerate() {
            assert!(!p.engines.is_empty(), "{} works nowhere", p.id);
            assert!(
                p.engines
                    .iter()
                    .all(|e| *e == ORIGINAL || crate::engines::def(e).is_some())
            );
            assert!(PATCHES.iter().skip(i + 1).all(|o| o.id != p.id));
            match &p.source {
                Source::Release { repo, dest, .. } => {
                    assert!(valid_repo(repo));
                    assert!(!dest.contains(".."));
                }
                Source::Zip {
                    page,
                    url,
                    sha256,
                    dest,
                    ..
                } => {
                    assert!(page.starts_with("https://") && url.starts_with("https://"));
                    assert_eq!(sha256.len(), 64);
                    assert!(!dest.contains(".."));
                }
                Source::Page(url) => assert!(url.starts_with("https://")),
            }
        }
    }

    #[test]
    fn gating_follows_the_engine_list() {
        let p = &PATCHES[0];
        assert!(compatible(p, ORIGINAL));
        assert!(!compatible(p, "dxengine"));
    }
}
