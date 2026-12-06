use crate::*;
use patches::{PATCHES, PatchDef, Source};

impl App {
    fn patch_backup(&self, id: &str) -> PathBuf {
        self.engines_root.with_file_name("patches").join(id)
    }

    fn patch_dest(&self, dest: &str) -> PathBuf {
        self.game_root.join(dest)
    }

    fn install_patch(&mut self, patch: &'static PatchDef) {
        // The UI disables the button, but the rule lives here too.
        if !patches::compatible(patch, &self.active_engine) {
            self.error = Some(format!(
                "{} only works with {}. Switch engine first.",
                patch.name,
                patch
                    .engines
                    .iter()
                    .map(|e| engines::display_name(e))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ));
            return;
        }
        let Some(dest) = patch.source.dest() else {
            return;
        };
        let (dest, backup) = (self.patch_dest(dest), self.patch_backup(patch.id));
        if backup.exists() {
            self.error = Some(format!("{} is already installed.", patch.name));
            return;
        }
        let (repo, asset_ok, prerelease) = match patch.source {
            Source::Release {
                repo,
                asset_ok,
                prerelease,
                ..
            } => (repo, asset_ok, prerelease),
            Source::Zip {
                url,
                sha256,
                version,
                folder,
                ..
            } => {
                self.start_job(format!("Installing {}…", patch.name), move |tx| {
                    let tx = tx.clone();
                    patch_store::install_url_archive(
                        url,
                        sha256,
                        folder,
                        &dest,
                        &backup,
                        version,
                        move |read, total| {
                            if total > 0 {
                                let _ = tx.send(JobMsg::Progress(read as f32 / total as f32));
                            }
                        },
                    )
                    .map(|m| {
                        format!(
                            "{} {} installed ({} files).",
                            patch.name,
                            m.tag,
                            m.created.len() + m.replaced.len()
                        )
                    })
                });
                return;
            }
            Source::Page(_) => return,
        };
        self.start_job(format!("Installing {}…", patch.name), move |tx| {
            let tx = tx.clone();
            let mut last = u32::MAX;
            patch_store::install_release(
                repo,
                prerelease,
                &asset_ok,
                &dest,
                &backup,
                move |read, total| {
                    if let Some(percent) = (read * 100).checked_div(total)
                        && percent as u32 != last
                    {
                        last = percent as u32;
                        let _ = tx.send(JobMsg::Progress(read as f32 / total as f32));
                    }
                },
            )
            .map(|m| {
                format!(
                    "{} {} installed ({} files).",
                    patch.name,
                    m.tag,
                    m.created.len() + m.replaced.len()
                )
            })
        });
    }

    fn remove_patch(&mut self, patch: &'static PatchDef) {
        let Some(dest) = patch.source.dest() else {
            return;
        };
        match patch_store::uninstall(&self.patch_dest(dest), &self.patch_backup(patch.id)) {
            Ok(()) => {
                self.refresh_engines();
                self.notice = Some(format!("{} removed; original files restored.", patch.name))
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub(crate) fn patches_ui(&mut self, ui: &mut Ui) {
        let busy = self.job.is_some();
        let mut install = None;
        let mut remove = None;
        panel(ui, "GAME PATCHES AND FIXES", |ui| {
            ui.label(
                RichText::new(format!(
                    "Active engine: {}. A patch is only offered when it works on that engine.",
                    engines::display_name(&self.active_engine)
                ))
                .color(DIM)
                .size(12.0),
            );
            for (kind, patch) in patches::KIND_ORDER.iter().flat_map(|kind| {
                PATCHES
                    .iter()
                    .filter(move |p| p.kind == *kind)
                    .map(move |p| (*kind, p))
            }) {
                if PATCHES
                    .iter()
                    .find(|p| p.kind == kind)
                    .is_some_and(|first| std::ptr::eq(first, patch))
                {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(kind.to_uppercase())
                            .color(AMBER)
                            .size(10.0)
                            .strong(),
                    );
                    ui.separator();
                }
                let ok = patches::compatible(patch, &self.active_engine);
                let has_backup =
                    patch.source.dest().is_some() && self.patch_backup(patch.id).exists();
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(PANEL_2)
                    .stroke(Stroke::new(1.0f32, LINE))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(patch.name)
                                    .color(if ok { TEXT } else { DIM })
                                    .size(14.0)
                                    .strong(),
                            );
                            ui.label(RichText::new(patch.kind).font(mono(10.0)).color(CYAN));
                            match &patch.source {
                                Source::Release { repo, .. } => {
                                    ui.hyperlink_to(
                                        RichText::new("GITHUB").font(mono(10.0)),
                                        format!("https://github.com/{repo}"),
                                    );
                                }
                                Source::Page(url) | Source::Zip { page: url, .. } => {
                                    ui.hyperlink_to(RichText::new("LINK").font(mono(10.0)), *url);
                                }
                            }
                            if has_backup {
                                ui.label(RichText::new("INSTALLED").font(mono(10.0)).color(PHOS));
                            }
                        });
                        ui.label(RichText::new(patch.blurb).color(DIM).size(12.0));
                        let works = patch
                            .engines
                            .iter()
                            .map(|e| engines::display_name(e))
                            .collect::<Vec<_>>()
                            .join(", ");
                        ui.label(
                            RichText::new(format!("works on: {works}"))
                                .font(mono(10.0))
                                .color(if ok { DIM } else { AMBER }),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| match &patch.source {
                            Source::Release { .. } | Source::Zip { .. } if has_backup => {
                                if ui.add_enabled(!busy, egui::Button::new("REMOVE")).clicked() {
                                    remove = Some(patch);
                                }
                            }
                            Source::Release { .. } | Source::Zip { .. } => {
                                if ui
                                    .add_enabled(ok && !busy, egui::Button::new("INSTALL"))
                                    .clicked()
                                {
                                    install = Some(patch);
                                }
                            }
                            Source::Page(url) => {
                                if ui.add_enabled(ok, egui::Button::new("OPEN PAGE")).clicked() {
                                    ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
                                }
                            }
                        });
                    });
            }
        });
        if let Some(patch) = install {
            self.install_patch(patch);
        }
        if let Some(patch) = remove {
            self.remove_patch(patch);
        }
    }
}
