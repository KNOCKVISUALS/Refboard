//! In-app updates: background check, download and install, and its Settings section.

use super::*;
use crate::updater::{self, Kind, Package, Release};
use std::sync::Mutex;

const FIRST_CHECK_AFTER: Duration = Duration::from_secs(8);

#[derive(Clone)]
enum Status {
    Idle,
    Checking,
    UpToDate,
    /// Found, but not downloading: automatic updates are off, or this copy can't update itself.
    Available(Release),
    Downloading(Release, u64),
    Ready(Release, Package, PathBuf),
    Failed(String),
}

pub(super) struct Updates {
    kind: Kind,
    dir: PathBuf,
    status: Arc<Mutex<Status>>,
    started: Instant,
    /// Looked at the disk once after start.
    primed: bool,
    dismissed: bool,
    /// Portable copy or Mac app: start the replaced program once this one has saved and closed.
    relaunch: Option<PathBuf>,
}

impl Updates {
    pub(super) fn new() -> Self {
        Self {
            kind: Kind::detect(),
            dir: storage::data_root().join("updates"),
            status: Arc::new(Mutex::new(Status::Idle)),
            started: Instant::now(),
            primed: false,
            dismissed: false,
            relaunch: None,
        }
    }

    fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or(Status::Idle)
    }

    fn set(&self, s: Status) {
        if let Ok(mut g) = self.status.lock() {
            *g = s;
        }
    }

    fn busy(&self) -> bool {
        matches!(self.status(), Status::Checking | Status::Downloading(..))
    }

    /// Check, and with `fetch_it` also download. `quiet` swallows failures.
    fn check(&self, ctx: &egui::Context, fetch_it: bool, quiet: bool) {
        if self.busy() {
            return;
        }
        self.set(Status::Checking);
        updater::mark_checked(&self.dir);
        let (kind, dir, status, ctx) = (self.kind, self.dir.clone(), self.status.clone(), ctx.clone());
        std::thread::spawn(move || {
            let put = |s: Status| {
                if let Ok(mut g) = status.lock() {
                    *g = s;
                }
                ctx.request_repaint();
            };
            match updater::check(&updater::https_get, updater::CURRENT, kind) {
                Ok(None) => put(Status::UpToDate),
                Ok(Some(r)) if fetch_it && r.package.is_ok() => fetch(r, &dir, quiet, put),
                Ok(Some(r)) => put(Status::Available(r)),
                Err(_) if quiet => put(Status::Idle),
                Err(e) => put(Status::Failed(format!("Update check failed: {e}"))),
            }
        });
    }

    fn download(&self, ctx: &egui::Context, release: Release) {
        if self.busy() {
            return;
        }
        self.set(Status::Downloading(release.clone(), 0));
        let (dir, status, ctx) = (self.dir.clone(), self.status.clone(), ctx.clone());
        std::thread::spawn(move || {
            fetch(release, &dir, false, |s| {
                if let Ok(mut g) = status.lock() {
                    *g = s;
                }
                ctx.request_repaint();
            })
        });
    }

    /// After the final save, as the very last thing this process does.
    pub(super) fn on_exit(&mut self) {
        if let Some(exe) = self.relaunch.take() {
            updater::relaunch(&exe);
        }
    }
}

fn fetch(r: Release, dir: &std::path::Path, quiet: bool, put: impl Fn(Status)) {
    let Ok(p) = r.package.clone() else { return };
    put(Status::Downloading(r.clone(), 0));
    let mut shown = 0;
    let res = updater::download(&updater::https_get, &p, dir, |n| {
        if n - shown >= p.size / 100 {
            shown = n;
            put(Status::Downloading(r.clone(), n));
        }
    });
    put(match res {
        Ok(path) => Status::Ready(r.clone(), p.clone(), path),
        Err(_) if quiet => Status::Available(r.clone()),
        Err(e) => Status::Failed(format!("Update failed: {e}")),
    });
}

impl RefboardApp {
    /// Once per frame: starts the daily background check when it is due.
    pub(super) fn tick_updates(&mut self, ctx: &egui::Context) {
        if cfg!(test) || self.updates.primed {
            return;
        }
        let age = self.updates.started.elapsed();
        if age < FIRST_CHECK_AFTER {
            ctx.request_repaint_after(FIRST_CHECK_AFTER - age);
            return;
        }
        self.updates.primed = true;
        let waiting = updater::clean_up(&self.updates.dir, updater::CURRENT);
        if self.state.settings.auto_update && (waiting || updater::due(&self.updates.dir)) {
            self.updates.check(ctx, true, true);
        }
    }

    /// Save, hand over to the installer (or swap the portable program) and close.
    fn restart_and_update(&mut self, ctx: &egui::Context) {
        let Status::Ready(_, package, path) = self.updates.status() else { return };
        if self.import_active {
            self.show_toast("Wait for the import to finish, then update", true);
            return;
        }
        self.commit_crop();
        self.sync_vp_to_board();
        if let Err(e) = storage::save_state(&self.state) {
            self.show_toast(format!("Not updating, because saving failed: {e}"), true);
            return;
        }
        let result = if !updater::verified(&path, &package) {
            Err("the downloaded file changed, check again".to_string())
        } else {
            match self.updates.kind {
                Kind::Installed => updater::run_installer(&path),
                Kind::Portable => std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| {
                    updater::swap_portable(&path, &exe)?;
                    self.updates.relaunch = Some(exe);
                    Ok(())
                }),
                Kind::Mac => std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| {
                    let app = updater::bundle_of(&exe)?;
                    updater::swap_bundle(&path, &app)?;
                    self.updates.relaunch = Some(app);
                    Ok(())
                }),
                Kind::Loose => Err("this copy can't update itself".into()),
            }
        };
        match result {
            Ok(()) => {
                // Saved once more on exit, so an older queued save can't have the last word.
                self.save_dirty_at = Some(Instant::now());
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Err(e) => {
                let msg = format!("Update failed: {e}");
                self.updates.set(Status::Failed(msg.clone()));
                self.show_toast(msg, true);
            }
        }
    }

    /// Small card offering the restart once an update is downloaded.
    pub(super) fn draw_update_card(&mut self, ctx: &egui::Context) {
        let Status::Ready(r, ..) = self.updates.status() else { return };
        if self.updates.dismissed || self.modal.is_some() || self.lightbox.is_some() || self.click_through.is_some() {
            return;
        }
        let (mut go, mut later) = (false, false);
        egui::Area::new(Id::new("update_card"))
            .order(Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(self.canvas_rect.right_bottom() - vec2(16.0, 44.0))
            .show(ctx, |ui| {
                menu_frame().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_width(236.0);
                    ui.label(egui::RichText::new(format!("Refboard {} is ready", r.version)).size(13.0).strong().color(th().text));
                    ui.label(egui::RichText::new("Your boards are saved first.").size(11.0).color(th().text_sec));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        go = ui_pill_btn(ui, "Restart & update", 150.0, false, true).clicked();
                        later = ui_pill_btn(ui, "Later", 80.0, false, true).clicked();
                    });
                });
            });
        if later {
            self.updates.dismissed = true;
        } else if go {
            self.restart_and_update(ctx);
        }
    }

    /// Update controls, drawn inside the Settings dialog.
    pub(super) fn update_section(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let small = |s: &str, c: Color32| egui::RichText::new(s).size(11.0).color(c);
        ui.label(egui::RichText::new("UPDATES").size(10.0).strong().color(th().text_muted));
        ui.label(format!("Refboard {}", updater::CURRENT));
        if ui
            .checkbox(&mut self.state.settings.auto_update, "Update automatically")
            .on_hover_text("Looks for a new version once a day and downloads it. You choose when to restart.")
            .changed()
        {
            self.schedule_save();
        }
        ui.add_space(4.0);

        let status = self.updates.status();
        let release = match &status {
            Status::Available(r) | Status::Downloading(r, _) | Status::Ready(r, ..) => Some(r.clone()),
            _ => None,
        };
        match &status {
            Status::Idle => {}
            Status::Checking => {
                ui.label(small("Checking…", th().text_sec));
            }
            Status::UpToDate => {
                ui.label(small("You have the latest version.", th().success));
            }
            Status::Failed(e) => {
                ui.label(small(e, th().danger));
            }
            Status::Available(r) => {
                ui.label(small(&format!("Version {} is available.", r.version), th().accent_bright));
                if let Err(why) = &r.package {
                    ui.label(small(why, th().text_sec));
                }
            }
            Status::Downloading(r, n) => {
                let total = r.package.as_ref().map_or(1, |p| p.size.max(1));
                ui.label(small(
                    &format!("Downloading {}: {:.1} of {:.1} MB", r.version, *n as f32 / 1048576.0, total as f32 / 1048576.0),
                    th().text_sec,
                ));
                let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                let frac = ctx.animate_value_with_time(Id::new("update_progress"), *n as f32 / total as f32, motion::secs(0.15));
                ui.painter().rect_filled(track, 3.0, th().well);
                let fill = Rect::from_min_size(track.min, vec2(track.width() * frac.clamp(0.0, 1.0), track.height()));
                ui.painter().rect_filled(fill, 3.0, th().accent);
            }
            Status::Ready(r, ..) => {
                ui.label(small(&format!("Version {} is ready to install.", r.version), th().success));
            }
        }
        if let Some(r) = release.as_ref().filter(|r| !r.notes.is_empty()) {
            egui::ScrollArea::vertical().id_salt("update_notes").max_height(90.0).show(ui, |ui| {
                ui.label(small(&r.notes, th().text_sec));
            });
        }
        ui.add_space(4.0);

        let w = ui.available_width();
        match status {
            Status::Ready(..) => {
                if ui_pill_btn(ui, "Restart & update", w, false, true).clicked() {
                    self.restart_and_update(&ctx);
                }
            }
            Status::Available(r) if r.package.is_ok() => {
                if ui_pill_btn(ui, "Download update", w, false, true).clicked() {
                    self.updates.download(&ctx, r);
                }
            }
            Status::Available(_) => {
                if ui_pill_btn(ui, "Open release page", w, false, true).clicked() {
                    let _ = open::that(updater::RELEASES_PAGE);
                }
            }
            _ => {
                if ui_pill_btn(ui, "Check now", w, false, !self.updates.busy()).clicked() {
                    self.updates.check(&ctx, self.state.settings.auto_update, false);
                }
            }
        }
        inspector_sep(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_download_is_refused_and_the_app_stays_open() {
        let ctx = egui::Context::default();
        let mut app = RefboardApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        let p = Package::sample();
        let r = Release { version: "9.0.0".into(), notes: String::new(), package: Ok(p.clone()) };
        let file = storage::data_root().join("changed.exe");
        std::fs::write(&file, "MZ").unwrap();
        app.updates.set(Status::Ready(r, p, file));
        for _ in 0..2 {
            let out = ctx.run(Default::default(), |ctx| app.ui(ctx));
            assert!(!out.shapes.is_empty());
        }
        let out = ctx.run(Default::default(), |ctx| app.restart_and_update(ctx));
        assert!(!out.viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::Close)));
        assert!(matches!(app.updates.status(), Status::Failed(_)) && app.updates.relaunch.is_none());
    }

    #[test]
    fn section_and_card_draw_in_every_state_and_never_act_alone() {
        let ctx = egui::Context::default();
        let mut app = RefboardApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        let pkg: Result<Package, String> = Err("no file".into());
        let r = Release { version: "9.0.0".into(), notes: "New things".into(), package: pkg };
        for s in [
            Status::Idle,
            Status::Checking,
            Status::UpToDate,
            Status::Available(r.clone()),
            Status::Downloading(r.clone(), 1),
            Status::Failed("x".into()),
        ] {
            app.updates.set(s);
            app.modal = Some(Modal::Settings);
            for _ in 0..2 {
                let _ = ctx.run(Default::default(), |ctx| app.ui(ctx));
            }
            app.modal = None;
            let out = ctx.run(Default::default(), |ctx| app.ui(ctx));
            let closes = out.viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::Close));
            assert!(!closes);
        }
    }
}
