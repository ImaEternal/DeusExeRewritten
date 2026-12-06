//! The LINKS menu: community, multiplayer, tools and reference sites.

use crate::*;

struct Group {
    title: &'static str,
    icon: Icon,
    color: Color32,
    links: &'static [(&'static str, &'static str, &'static str)],
}

const HQ: (&str, &str) = ("Deus Ex Community HQ", "https://discord.gg/jCFJ3A6");

const GROUPS: &[Group] = &[
    Group {
        title: "DISCORD AND COMMUNITY",
        icon: Icon::Chat,
        color: Color32::from_rgb(120, 140, 255),
        links: &[
            (
                "PlayDeusEx Discord",
                "Play with others",
                "https://discord.gg/FD2H3ZfZaJ",
            ),
            (
                "Deus Ex Discord server list",
                "Every community server",
                "https://deusexhq.gitlab.io/kb/discord.html",
            ),
            (
                "Alpha forums",
                "dxalpha.com",
                "http://www.dxalpha.com/forum",
            ),
            (
                "FGS forums",
                "gravity-world.com",
                "https://gravity-world.com/",
            ),
            (
                "Ken's DXMP clans and links",
                "Clans and community",
                "https://syntheticdx.github.io/Lore/",
            ),
        ],
    },
    Group {
        title: "GET DEUS EX",
        icon: Icon::Cart,
        color: AMBER,
        links: &[
            ("GOG", "Buy Deus Ex", "https://www.gog.com/game/deus_ex"),
            (
                "Steam",
                "Buy Deus Ex",
                "https://store.steampowered.com/app/6910",
            ),
            (
                "Patch 1112fm (English)",
                "For retail discs",
                "https://coding.hanfling.de/launch/mirror/DeusExMPPatch1112fm.exe",
            ),
            (
                "Patch 1112fm (German)",
                "For retail discs",
                "https://coding.hanfling.de/launch/mirror/DeusExMPPatch1112fm_d1.exe",
            ),
            (
                "Patch 1112fm (French)",
                "For retail discs",
                "https://coding.hanfling.de/launch/mirror/DeusExMPPatch1112fm_f1.exe",
            ),
        ],
    },
    Group {
        title: "MULTIPLAYER",
        icon: Icon::Globe,
        color: PHOS,
        links: &[
            (
                "Deus Ex Network",
                "Servers and files",
                "http://www.deusexnetwork.com/",
            ),
            (
                "Deus Ex Network files",
                "Downloads",
                "https://www.deusexnetwork.com/files",
            ),
            (
                "DXMP knowledge base",
                "Guides",
                "https://deusexhq.github.io/",
            ),
            (
                "Master server guide",
                "Join after GameSpy",
                "https://deusexhq.github.io/#dxms/",
            ),
            (
                "HX Co-op install guide",
                "Co-op client",
                "https://wiki.deusexcoop.com/index.php?title=Installation",
            ),
            (
                "DXMP mod collection",
                "ModDB",
                "https://www.moddb.com/games/deus-ex/addons/deusex-mods",
            ),
            (
                "Community Update",
                "Unofficial patch package",
                "https://github.com/Defaultplayer001/Deus-Ex-Universe-Community-Update-/tree/master/%5B1.0%5D%20Deus%20Ex%20-%20Windows-Linux-macOS-Android",
            ),
        ],
    },
    Group {
        title: "GRAPHICS, AUDIO, INPUT",
        icon: Icon::Monitor,
        color: CYAN,
        links: &[
            (
                "Han's Launcher",
                "Various fixes",
                "https://coding.hanfling.de/launch/",
            ),
            (
                "Han's OpenGL",
                "Renderer",
                "https://coding.hanfling.de/opengldrv/",
            ),
            (
                "cwdohnal OpenGL",
                "Renderer",
                "http://www.cwdohnal.com/utglr/dxglr21.zip",
            ),
            (
                "cwdohnal DirectX 9",
                "Renderer",
                "http://www.cwdohnal.com/utglr/dxd3d9r13.zip",
            ),
            (
                "Kentie DirectX 10",
                "Renderer",
                "http://kentie.net/article/d3d10drv/files/d3d10drv-v29.zip",
            ),
            (
                "DirectX 11 renderer",
                "ModDB",
                "https://www.moddb.com/mods/unreal-directx11-renderer-for-ut-ug-rune-and-dx/downloads",
            ),
            (
                "nGlide",
                "Glide wrapper",
                "http://www.zeus-software.com/downloads/nglide/d-1.html",
            ),
            (
                "Han's Cluster",
                "Audio",
                "https://coding.hanfling.de/cluster/",
            ),
            (
                "OpenAL",
                "Audio",
                "http://www.oldunreal.com/betatest/OpenAL_v2.4.8_DeusEx.7z",
            ),
            (
                "SwFMOD",
                "Audio",
                "https://sourceforge.net/projects/swfmod/files/latest/download",
            ),
            (
                "Mouse speed fix",
                "UI fast-mouse bug",
                "https://coding.hanfling.de/launch/release/ExtensionDll-HexPatch-20220616.zip",
            ),
        ],
    },
    Group {
        title: "MAPPING AND MODDING",
        icon: Icon::Gear,
        color: Color32::from_rgb(200, 130, 255),
        links: &[
            (
                "Deus Ex SDK",
                "Deus Ex Network",
                "https://www.deusexnetwork.com/files/DX1/editing/tools/8877/DeusExSDK1112f.exe",
            ),
            (
                "Editing Pack 2.2",
                "Mega",
                "https://mega.nz/file/xdolCKhQ#mHTcieumxWGt1kxawAaHEbo26145cJsHmF97uoJDwC0",
            ),
            (
                "Hanfling's UnrealEd patch",
                "Editor",
                "http://coding.hanfling.de/launch/release/EditorPatch-20190628.zip",
            ),
            (
                "UnrealEd Visual Basic runtime",
                "Editor fix",
                "https://coding.hanfling.de/launch/mirror/unrealedfix4.exe",
            ),
            (
                "Hanfling's HTK",
                "Toolkit",
                "http://coding.hanfling.de/launch/release/HTK-20160618.zip",
            ),
            (
                "Hanfling's fixed UCC",
                "Compiler",
                "https://drive.google.com/file/d/1a7psMDbcFTcGbjj-_2yf3z9zjDZTOVTw",
            ),
            (
                "ActorX with Deus Ex support",
                "Max 2016 / Maya 2016.5",
                "http://coding.hanfling.de/launch/release/ActorX-Hanfling-20170000_[Max2016_Maya2016.5].zip",
            ),
            (
                "Map Exporter",
                "PolaricEntropy",
                "https://deusexhq.gitlab.io/kb/MapExporter.zip",
            ),
            (
                "Unreal brush exporter",
                "Blender 2.7",
                "https://gist.github.com/wallabra/40987ebe8057d1726eb042a3d1d44c41",
            ),
            (
                "Blender mesh importer/exporter",
                "UE1 vertex mesh",
                "https://github.com/Skywolf285/UE1-VertexMesh-Blender-IO",
            ),
            (
                "Bright 181",
                "With PS plugin",
                "https://coding.hanfling.de/launch/mirror/bright181.zip",
            ),
            (
                "Bright 183",
                "Newer",
                "https://coding.hanfling.de/launch/mirror/Bright183.zip",
            ),
            (
                "Alphapal",
                "Palette tool",
                "https://coding.hanfling.de/launch/mirror/alphapal.zip",
            ),
            (
                "DXIW editing files",
                "Planet Deus Ex",
                "https://www.deusexnetwork.com/files/PlanetDeusEx-ru/files/dxiw",
            ),
            (
                "Weather effects mod",
                "ModDB",
                "https://www.moddb.com/mods/precipitation",
            ),
            (
                "More Triggers",
                "Off Topic forum",
                "http://www.offtopicproductions.com/forum/download/file.php?id=810",
            ),
            (
                "Deus Ex Help",
                "MediaFire",
                "http://www.mediafire.com/?1xpizh1h1el7epo",
            ),
        ],
    },
    Group {
        title: "GUIDES AND REFERENCE",
        icon: Icon::Book,
        color: GREEN,
        links: &[
            (
                "Markie's modding setup guide",
                "Vanilla Matters wiki",
                "https://github.com/TheMarkie/VanillaMatters/wiki/Setting-Up-Deus-Ex-for-modding",
            ),
            (
                "Deus Ex class reference",
                "Engine classes",
                "https://codedmind.gitlab.io/doc/Engine.html",
            ),
            (
                "Tack's Lab",
                "Mapping tutorials",
                "https://www.dx-revision.com/dxtutorials/tack/",
            ),
            (
                "Constructor tutorials",
                "Mapping tutorials",
                "https://www.dx-revision.com/dxtutorials/constructor/tutorials.htm",
            ),
            (
                "Nelizmastr UnrealEd videos",
                "YouTube",
                "https://www.youtube.com/watch?v=T64y2xPC__M&list=PL4ACFF629ACF16E8E",
            ),
            (
                "Deus Ex ModDB",
                "Mods",
                "https://www.moddb.com/games/deus-ex/mods",
            ),
            (
                "Unreal Engine ModDB",
                "Engine 1",
                "https://www.moddb.com/engines/unreal-engine-1",
            ),
            (
                "Deus Ex wiki",
                "Wikia",
                "http://deusex.wikia.com/wiki/Deus_Ex",
            ),
            ("Kentie.net", "Deus Exe author", "http://kentie.net/"),
        ],
    },
];

fn open(ui: &Ui, url: &str) {
    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
}

/// A menu row: icon, name, and a dim hint, opening `url` when clicked.
fn item(ui: &mut Ui, icon: Icon, color: Color32, name: &str, hint: &str, url: &str) {
    let response = ui
        .horizontal(|ui| {
            paint_icon(ui, icon, 12.0, color);
            ui.add(egui::Button::new(RichText::new(name).color(TEXT).size(12.5)).frame(false))
                .on_hover_text(url)
        })
        .inner;
    if !hint.is_empty() {
        ui.label(RichText::new(hint).font(mono(9.5)).color(DIM));
    }
    if response.clicked() {
        open(ui, url);
        ui.close_menu();
    }
}

/// The LINKS dropdown for the top bar.
pub(crate) fn links_menu(ui: &mut Ui) {
    ui.menu_button(RichText::new("LINKS").font(mono(11.0)), |ui| {
        ui.set_min_width(250.0);
        item(
            ui,
            Icon::Chat,
            Color32::from_rgb(120, 140, 255),
            HQ.0,
            "Discord",
            HQ.1,
        );
        ui.separator();
        for group in GROUPS {
            ui.menu_button(
                RichText::new(group.title)
                    .font(mono(10.5))
                    .color(group.color),
                |ui| {
                    ui.set_min_width(260.0);
                    for (name, hint, url) in group.links {
                        item(ui, group.icon, group.color, name, hint, url);
                        ui.add_space(2.0);
                    }
                },
            );
        }
    });
}
