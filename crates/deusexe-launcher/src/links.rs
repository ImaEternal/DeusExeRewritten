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
                "play with others",
                "https://discord.gg/FD2H3ZfZaJ",
            ),
            (
                "Discord server list",
                "every community",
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
                "Ken's DXMP clans",
                "clans and links",
                "https://syntheticdx.github.io/Lore/",
            ),
        ],
    },
    Group {
        title: "GET DEUS EX",
        icon: Icon::Cart,
        color: AMBER,
        links: &[
            ("GOG", "buy", "https://www.gog.com/game/deus_ex"),
            ("Steam", "buy", "https://store.steampowered.com/app/6910"),
        ],
    },
    Group {
        title: "MULTIPLAYER",
        icon: Icon::Globe,
        color: PHOS,
        links: &[
            (
                "Deus Ex Network",
                "servers and files",
                "http://www.deusexnetwork.com/",
            ),
            (
                "DXMP knowledge base",
                "guides",
                "https://deusexhq.github.io/",
            ),
            (
                "Master server guide",
                "join after GameSpy",
                "https://deusexhq.github.io/#dxms/",
            ),
            (
                "HX Co-op guide",
                "co-op client",
                "https://wiki.deusexcoop.com/index.php?title=Installation",
            ),
            (
                "DXMP mod collection",
                "ModDB",
                "https://www.moddb.com/games/deus-ex/addons/deusex-mods",
            ),
        ],
    },
    Group {
        title: "GUIDES AND REFERENCE",
        icon: Icon::Book,
        color: GREEN,
        links: &[
            (
                "Modding setup guide",
                "Vanilla Matters wiki",
                "https://github.com/TheMarkie/VanillaMatters/wiki/Setting-Up-Deus-Ex-for-modding",
            ),
            (
                "Class reference",
                "engine classes",
                "https://codedmind.gitlab.io/doc/Engine.html",
            ),
            (
                "Tack's Lab",
                "mapping",
                "https://www.dx-revision.com/dxtutorials/tack/",
            ),
            (
                "Constructor tutorials",
                "mapping",
                "https://www.dx-revision.com/dxtutorials/constructor/tutorials.htm",
            ),
            (
                "UnrealEd video tutorials",
                "YouTube",
                "https://www.youtube.com/watch?v=T64y2xPC__M&list=PL4ACFF629ACF16E8E",
            ),
            (
                "Deus Ex ModDB",
                "mods",
                "https://www.moddb.com/games/deus-ex/mods",
            ),
            (
                "Unreal Engine ModDB",
                "engine 1",
                "https://www.moddb.com/engines/unreal-engine-1",
            ),
            (
                "Deus Ex wiki",
                "wikia",
                "http://deusex.wikia.com/wiki/Deus_Ex",
            ),
            ("Kentie.net", "Deus Exe author", "http://kentie.net/"),
        ],
    },
];

fn open(ui: &Ui, url: &str) {
    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
}

/// A full-width row: icon, name, dim hint on the right. Opens `url` on click.
fn item(ui: &mut Ui, icon: Icon, color: Color32, name: &str, hint: &str, url: &str) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::click());
    let response = response.on_hover_text(url);
    if response.hovered() {
        ui.painter().rect_filled(rect, 2.0, PANEL_2);
        ui.painter().rect_stroke(
            rect,
            2.0,
            Stroke::new(1.0f32, color),
            egui::StrokeKind::Inside,
        );
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        egui::vec2(12.0, 12.0),
    );
    paint_icon_at(ui.painter(), icon, icon_rect, color);
    ui.painter().text(
        egui::pos2(rect.left() + 30.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        FontId::proportional(12.5),
        TEXT,
    );
    ui.painter().text(
        egui::pos2(rect.right() - 8.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        hint,
        mono(9.5),
        DIM,
    );
    if response.clicked() {
        open(ui, url);
        ui.close_menu();
    }
}

/// The LINKS dropdown for the top bar: one flat, scrollable list.
pub(crate) fn links_menu(ui: &mut Ui) {
    ui.menu_button(RichText::new("LINKS").font(mono(11.0)), |ui| {
        ui.set_width(340.0);
        egui::ScrollArea::vertical()
            .max_height(480.0)
            .show(ui, |ui| {
                item(
                    ui,
                    Icon::Chat,
                    Color32::from_rgb(120, 140, 255),
                    HQ.0,
                    "discord",
                    HQ.1,
                );
                for group in GROUPS {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        paint_icon(ui, group.icon, 12.0, group.color);
                        ui.label(
                            RichText::new(group.title)
                                .font(mono(10.0))
                                .strong()
                                .color(group.color),
                        );
                    });
                    ui.separator();
                    for (name, hint, url) in group.links {
                        item(ui, group.icon, group.color, name, hint, url);
                    }
                }
            });
    });
}
