use super::*;
use crate::tray::HotKey;

const ON_WINDOWS: bool = cfg!(target_os = "windows");

#[derive(Default)]
pub(super) struct GlobalKeys {
    sent: Option<Vec<(HotKey, u32, u32)>>,
    answered: bool,
    tab_open: bool,
    taken: Vec<HotKey>,
    recording: Option<HotKey>,
    problem: Option<(HotKey, String)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Combo {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: Key,
}

impl Combo {
    fn parse(text: &str) -> Option<Self> {
        let mut rest = text;
        let mut take = |m: &str| rest.strip_prefix(m).map(|r| rest = r).is_some();
        let (ctrl, alt, shift) = (take("Ctrl+"), take("Alt+"), take("Shift+"));
        Some(Self { ctrl, alt, shift, key: Key::from_name(rest)? }).filter(|c| c.wrong().is_none())
    }

    fn label(self) -> String {
        let part = |on: bool, name: &'static str| if on { name } else { "" };
        format!("{}{}{}{}", part(self.ctrl, "Ctrl+"), part(self.alt, "Alt+"), part(self.shift, "Shift+"), self.key.name())
    }

    fn wrong(self) -> Option<&'static str> {
        // one modifier would steal things like ctrl+c from every other program
        if [self.ctrl, self.alt, self.shift].iter().filter(|m| **m).count() < 2 {
            Some("Hold two of Ctrl, Alt and Shift with the key")
        } else if code(self.key).is_none() {
            Some("Use a letter, a number, an arrow or F1 to F11")
        } else {
            None
        }
    }

    fn codes(self) -> Option<(u32, u32)> {
        Some((self.alt as u32 | (self.ctrl as u32) << 1 | (self.shift as u32) << 2, code(self.key)?))
    }
}

fn code(key: Key) -> Option<u32> {
    let name = key.name();
    let one = name.bytes().next().filter(|_| name.len() == 1);
    Some(match key {
        Key::Space => 0x20,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::End => 0x23,
        Key::Home => 0x24,
        Key::ArrowLeft => 0x25,
        Key::ArrowUp => 0x26,
        Key::ArrowRight => 0x27,
        Key::ArrowDown => 0x28,
        Key::Insert => 0x2D,
        // windows keeps f12 for debuggers
        Key::F12 => return None,
        _ => match one {
            Some(c) if c.is_ascii_uppercase() || c.is_ascii_digit() => c as u32,
            _ => 0x6F + name.strip_prefix('F')?.parse::<u32>().ok().filter(|n| (1..=24).contains(n))?,
        },
    })
}

fn name(k: HotKey) -> &'static str {
    match k {
        HotKey::Show => "Show or hide Refboard",
        HotKey::Paste => "Paste onto the board",
        HotKey::ClickThrough => "Click-through",
        HotKey::Eyedropper => "Eyedropper",
    }
}

enum Heard {
    Nothing,
    Cancel,
    Keys(Combo),
}

fn listen(ctx: &egui::Context) -> Heard {
    ctx.input_mut(|i| {
        let mut heard = Heard::Nothing;
        let mods = i.modifiers;
        let combo = |m: egui::Modifiers, key| Heard::Keys(Combo { ctrl: m.ctrl, alt: m.alt, shift: m.shift, key });
        i.events.retain(|e| {
            match e {
                egui::Event::Key { key: Key::Escape, pressed: true, .. } => heard = Heard::Cancel,
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
                    // shift+1 arrives as "!", the physical key knows better
                    let key = physical_key.filter(|_| code(*key).is_none()).unwrap_or(*key);
                    heard = combo(*modifiers, key);
                }
                egui::Event::Copy => heard = combo(mods, Key::C),
                egui::Event::Cut => heard = combo(mods, Key::X),
                egui::Event::Paste(_) => heard = combo(mods, Key::V),
                egui::Event::Key { .. } | egui::Event::Text(_) => {}
                _ => return true,
            }
            false
        });
        heard
    })
}

impl RefboardApp {
    fn global_key(&self, k: HotKey) -> &str {
        let s = &self.state.settings;
        match k {
            HotKey::Show => &s.key_show,
            HotKey::Paste => &s.key_paste,
            HotKey::ClickThrough => &s.key_click_through,
            HotKey::Eyedropper => &s.key_eyedropper,
        }
    }

    fn set_global_key(&mut self, k: HotKey, text: String) {
        let s = &mut self.state.settings;
        match k {
            HotKey::Show => s.key_show = text,
            HotKey::Paste => s.key_paste = text,
            HotKey::ClickThrough => s.key_click_through = text,
            HotKey::Eyedropper => s.key_eyedropper = text,
        }
        self.global_keys.problem = None;
        self.schedule_save();
    }

    fn wanted_keys(&self) -> Vec<(HotKey, u32, u32)> {
        if !self.state.settings.global_keys || self.global_keys.recording.is_some() {
            return Vec::new();
        }
        let codes = |k| Combo::parse(self.global_key(k))?.codes().map(|(mods, code)| (k, mods, code));
        HotKey::ALL.into_iter().filter_map(codes).collect()
    }

    pub(super) fn sync_global_keys(&mut self) {
        let tab = matches!(self.modal, Some(Modal::Settings)) && self.fx.settings_tab == "keys";
        if !tab {
            self.global_keys.recording = None;
        }
        let was_open = std::mem::replace(&mut self.global_keys.tab_open, tab);
        if tab && !was_open && !self.global_keys.taken.is_empty() {
            self.global_keys.sent = None;
        }
        // leave them alone here, one of them may be the only way out
        if self.click_through.is_some() {
            return;
        }
        let want = self.wanted_keys();
        let Some(tray) = &self.tray else { return };
        if self.global_keys.sent.as_ref() != Some(&want) {
            tray.set_keys(want.clone());
            self.global_keys.sent = Some(want);
            self.global_keys.answered = false;
        }
    }

    pub(super) fn global_keys_answer(&mut self, taken: Vec<HotKey>) {
        self.global_keys.answered = true;
        let fresh: Vec<&str> = taken.iter().filter(|k| !self.global_keys.taken.contains(k)).map(|k| self.global_key(*k)).collect();
        if !fresh.is_empty() && !matches!(self.modal, Some(Modal::Settings)) {
            let verb = if fresh.len() == 1 { "is" } else { "are" };
            let msg = format!("{} {verb} used by another program. Choose other keys in Settings > Keys.", fresh.join(" and "));
            self.show_toast(msg, true);
        }
        if self.global_keys.recording.is_none() {
            self.global_keys.taken = taken;
        }
    }

    pub(super) fn active_global_key(&self, k: HotKey) -> Option<String> {
        let g = &self.global_keys;
        let held = g.answered && !g.taken.contains(&k) && g.sent.as_ref().is_some_and(|s| s.iter().any(|x| x.0 == k));
        held.then(|| self.global_key(k).to_string())
    }

    pub(super) fn global_key_rows(&self) -> Vec<(String, String)> {
        if !ON_WINDOWS || !self.state.settings.global_keys {
            return Vec::new();
        }
        let set = HotKey::ALL.into_iter().filter(|k| Combo::parse(self.global_key(*k)).is_some());
        set.map(|k| (name(k).into(), self.global_key(k).into())).collect()
    }

    pub(super) fn global_key_pressed(&mut self, ctx: &egui::Context, k: HotKey) {
        match k {
            HotKey::Show if self.closes_to_tray() => self.close_window(ctx),
            HotKey::Show => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            HotKey::ClickThrough => self.toggle_click_through(ctx),
            HotKey::Eyedropper => self.eyedropper_anywhere(ctx),
            HotKey::Paste => {
                self.finish_edit();
                self.commit_crop();
                self.toast = None;
                let at = self.viewport_center_world();
                self.paste_clipboard(at);
                let unseen = self.in_tray || ctx.input(|i| i.viewport().minimized == Some(true));
                if let Some(t) = self.tray.as_ref().filter(|_| unseen) {
                    match &self.toast {
                        Some((msg, true, ..)) => t.say("Nothing was pasted", msg),
                        _ => t.say("Pasted", &format!("Added to {}", self.active_board().name)),
                    }
                }
            }
        }
    }

    fn try_global_key(&mut self, k: HotKey, c: Combo) {
        let label = c.label();
        let other = HotKey::ALL.into_iter().find(|o| *o != k && self.global_key(*o) == label);
        let inside = commands::used_by(c.key, c.ctrl, c.alt, c.shift).filter(|a| k != HotKey::ClickThrough || a.id != "click_through");
        let problem = if let Some(p) = c.wrong() {
            p.to_string()
        } else if let Some(o) = other {
            format!("{label} is already set for {}", name(o))
        } else if let Some(a) = inside {
            format!("{label} already does this in Refboard: {}", a.name.trim_end_matches('…'))
        } else {
            self.global_keys.recording = None;
            self.set_global_key(k, label);
            return;
        };
        self.global_keys.problem = Some((k, problem));
    }

    pub(super) fn keys_settings(&mut self, ui: &mut egui::Ui) {
        if let Some(k) = self.global_keys.recording {
            match listen(ui.ctx()) {
                Heard::Nothing => {}
                Heard::Cancel => (self.global_keys.recording, self.global_keys.problem) = (None, None),
                Heard::Keys(c) => self.try_global_key(k, c),
            }
        }
        if overlays::toggle_row(
            ui,
            "Shortcuts in any program",
            "They also work while Refboard is minimized or in the tray.",
            &mut self.state.settings.global_keys,
        ) {
            (self.global_keys.recording, self.global_keys.problem) = (None, None);
            self.schedule_save();
        }
        if !self.state.settings.global_keys {
            return;
        }
        inspector_sep(ui);
        for k in HotKey::ALL {
            ui.push_id(name(k), |ui| self.global_key_row(ui, k));
        }
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Click a shortcut, then press the new keys. Esc cancels.").size(11.0).color(th().text_sec));
        ui.add_space(8.0);
        let usual = crate::model::Settings::default();
        let s = &self.state.settings;
        let changed = [&s.key_show, &s.key_paste, &s.key_click_through, &s.key_eyedropper]
            != [&usual.key_show, &usual.key_paste, &usual.key_click_through, &usual.key_eyedropper];
        if ui_pill_btn(ui, "Use the standard keys", ui.available_width(), false, changed).clicked() {
            self.global_keys.recording = None;
            self.set_global_key(HotKey::Show, usual.key_show);
            self.set_global_key(HotKey::Paste, usual.key_paste);
            self.set_global_key(HotKey::ClickThrough, usual.key_click_through);
            self.set_global_key(HotKey::Eyedropper, usual.key_eyedropper);
        }
    }

    fn global_key_row(&mut self, ui: &mut egui::Ui, k: HotKey) {
        const CLEAR: f32 = 26.0;
        let recording = self.global_keys.recording == Some(k);
        let set = Combo::parse(self.global_key(k)).is_some();
        let label = match self.global_key(k) {
            _ if recording => "Press keys…".to_string(),
            t if set => t.to_string(),
            _ => "Not set".to_string(),
        };
        let p = ui.painter().clone();
        let w = ui.available_width();
        let btn_w = (p.layout_no_wrap(label.clone(), FontId::proportional(11.5), th().text).size().x + 22.0).max(112.0);
        let text = p.layout(name(k).into(), FontId::proportional(12.5), th().text, (w - btn_w - CLEAR - 14.0).max(60.0));
        let (r, _) = ui.allocate_exact_size(vec2(w, text.size().y.max(27.0) + 4.0), Sense::hover());
        p.galley(pos2(r.left(), r.center().y - text.size().y * 0.5), text, th().text);
        let at = |right: f32, w: f32| Rect::from_min_size(pos2(right - w, r.center().y - 13.5), vec2(w, 27.0));
        let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(at(r.right() - CLEAR - 4.0, btn_w)));
        if ui_pill_btn(&mut cell, &label, btn_w, false, true).clicked() {
            self.global_keys.problem = None;
            self.global_keys.recording = (!recording).then_some(k);
        }
        if recording {
            focus_ring(&p, at(r.right() - CLEAR - 4.0, btn_w), R_SM);
        }
        if set {
            let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(at(r.right(), CLEAR)));
            if ui_icon_btn(&mut cell, Icon::X, 11.0, CLEAR, false, false, "Remove this shortcut").clicked() {
                self.global_keys.recording = None;
                self.set_global_key(k, String::new());
            }
        }
        let problem = match &self.global_keys.problem {
            Some((at, p)) if *at == k => Some(p.clone()),
            _ if set && !recording && self.global_keys.taken.contains(&k) => Some("Another program uses these keys. Choose others.".into()),
            _ => None,
        };
        if let Some(t) = problem {
            ui.label(egui::RichText::new(t).size(11.0).color(th().danger));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Rig;
    use super::*;
    use egui::Modifiers;

    const BOTH: Modifiers = Modifiers { ctrl: true, command: true, shift: true, alt: false, mac_cmd: false };

    fn recording(k: HotKey) -> Rig {
        let mut r = Rig::new();
        r.app.open_settings("keys");
        r.frame(vec![]);
        r.app.global_keys.recording = Some(k);
        r
    }

    #[test]
    fn standard_keys_are_valid_and_free_inside_the_app() {
        let r = Rig::new();
        assert_eq!(r.app.wanted_keys(), [(HotKey::Show, 6, 0x76), (HotKey::Paste, 6, 0x75), (HotKey::ClickThrough, 6, 0x77), (HotKey::Eyedropper, 6, 0x78)]);
        for k in [HotKey::Show, HotKey::Paste] {
            let c = Combo::parse(r.app.global_key(k)).unwrap();
            assert!(commands::used_by(c.key, c.ctrl, c.alt, c.shift).is_none());
        }
    }

    #[test]
    fn combos_survive_being_saved() {
        for t in ["Ctrl+Alt+R", "Ctrl+Alt+Shift+7", "Alt+Shift+F11", "Ctrl+Shift+Space", "Ctrl+Alt+Left"] {
            assert_eq!(Combo::parse(t).unwrap().label(), t);
        }
        for t in ["", "R", "Ctrl+C", "Shift+F4", "Ctrl+Shift+F12", "Ctrl+Shift+Enter", "Ctrl+Shift+", "nonsense é"] {
            assert!(Combo::parse(t).is_none(), "{t}");
        }
    }

    #[test]
    fn pressing_keys_records_them_and_keeps_the_dialog_open() {
        let mut r = recording(HotKey::Show);
        assert!(r.app.wanted_keys().is_empty(), "nothing fires while you choose");
        r.key(Key::J, Modifiers { ctrl: true, command: true, alt: true, ..Default::default() });
        assert_eq!(r.app.state.settings.key_show, "Ctrl+Alt+J");
        assert!(r.app.global_keys.recording.is_none() && r.app.modal.is_some());

        r.app.global_keys.recording = Some(HotKey::Show);
        r.key(Key::Escape, Modifiers::NONE);
        assert!(r.app.global_keys.recording.is_none() && matches!(r.app.modal, Some(Modal::Settings)));
        assert_eq!(r.app.state.settings.key_show, "Ctrl+Alt+J");
        r.key(Key::Escape, Modifiers::NONE);
        assert!(r.app.modal.is_none(), "the next one closes the dialog");
    }

    #[test]
    fn bad_and_doubled_keys_are_refused_with_a_reason() {
        for (key, mods, why) in [
            (Key::C, Modifiers { ctrl: true, command: true, ..Default::default() }, "two of"),
            (Key::F12, BOTH, "F1 to F11"),
            (Key::F6, BOTH, "Paste"),
            (Key::A, BOTH, "Always on top"),
        ] {
            let mut r = recording(HotKey::Show);
            r.key(key, mods);
            let (_, said) = r.app.global_keys.problem.clone().unwrap();
            assert!(said.contains(why), "{said}");
            assert_eq!(r.app.state.settings.key_show, "Ctrl+Shift+F7");
        }
        let mut r = recording(HotKey::ClickThrough);
        r.key(Key::F8, BOTH);
        assert!(r.app.global_keys.problem.is_none(), "its own keys are fine");
    }

    #[test]
    fn shifted_numbers_use_the_real_key() {
        let mut r = recording(HotKey::Paste);
        r.mods = BOTH;
        r.frame(vec![egui::Event::Key { key: Key::Exclamationmark, physical_key: Some(Key::Num1), pressed: true, repeat: false, modifiers: BOTH }]);
        assert_eq!(r.app.state.settings.key_paste, "Ctrl+Shift+1");
    }

    #[test]
    fn a_minimized_window_keeps_its_view() {
        let mut r = Rig::new();
        r.frame(vec![]);
        let before = r.app.canvas_rect;
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::ZERO)), ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().minimized = Some(true);
        let app = &mut r.app;
        let _ = r.ctx.run(input, |ctx| app.ui(ctx));
        assert_eq!(r.app.canvas_rect, before);
    }

    #[test]
    fn a_conflict_is_told_once_and_off_means_off() {
        let mut r = Rig::new();
        r.app.global_keys.sent = Some(r.app.wanted_keys());
        r.app.global_keys_answer(vec![HotKey::Paste]);
        assert!(r.app.toast.as_ref().is_some_and(|t| t.1 && t.0.contains("Ctrl+Shift+F6 is used by another program")));
        assert!(r.app.active_global_key(HotKey::Paste).is_none() && r.app.active_global_key(HotKey::Show).is_some());
        r.app.toast = None;
        r.app.global_keys_answer(vec![HotKey::Paste]);
        assert!(r.app.toast.is_none());
        r.app.state.settings.global_keys = false;
        assert!(r.app.wanted_keys().is_empty() && r.app.global_key_rows().is_empty());
    }
}
