//! The settings screen lives on the LCD so it is available with both hosts.
use crate::{
    app::{App, Screen},
    clock,
    consoles::*,
    emu::*,
    grip::{DEFAULT_DISTANCE, DEFAULT_HEIGHT, DISTANCES, HEIGHTS, ORIGINAL_HOLD},
    keeper::Keeper,
};
use std::fmt::Write;
use std::path::{Path, PathBuf};

// The model is shared. Only the settings starting at Shell have profile overrides.
const MODEL_ROW: usize = 1;
const SETTINGS_START: usize = MODEL_ROW + 1;
const SHELL_ROW: usize = SETTINGS_START + SHELL;
const RTC_ROW: usize = SETTINGS_START + COUNT;
const EXTRAS_ROW: usize = RTC_ROW + 1;
const GTA_STICKS_ROW: usize = EXTRAS_ROW + 1;
const OFF_HEIGHT_ROW: usize = GTA_STICKS_ROW + 1;
const HEIGHT_ROW: usize = OFF_HEIGHT_ROW + 1;
const DISTANCE_ROW: usize = HEIGHT_ROW + 1;
const LEFT_AB_ROW: usize = DISTANCE_ROW + 1;
const PANEL_ROWS: usize = LEFT_AB_ROW + 1;

pub struct Panel {
    pub title: String,
    pub row: usize,
    pub lines: Vec<String>,
    pub footer: String,
    pub revision: u64,
}
pub struct Settings {
    pub values: Values,
    pub extras: bool,
    pub world: bool,
    pub(super) slate: bool,
    pub gta_sticks: bool,
    pub(super) hold_height_off: usize,
    pub(super) hold_height: usize,
    pub(super) hold_distance: usize,
    pub left_ab: bool,
    file: PathBuf,
    scope: usize,
    row: usize,
    revision: u64,
    confirm: bool,
}

impl Settings {
    pub fn read(data: &Path) -> Self {
        let file = data.join("settings.ini");
        let mut values = Values::read(data.join("consoles"));
        let mut extras = false;
        let mut world = true;
        let mut slate = false;
        let mut gta_sticks = false;
        let mut hold_height_off = ORIGINAL_HOLD.0;
        let mut hold_height = DEFAULT_HEIGHT;
        let mut hold_distance = DEFAULT_DISTANCE;
        let mut left_ab = false;
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            match k {
                "extras" => extras = v == "1",
                "model" => world = v != "0",
                "handheld" => slate = v.eq_ignore_ascii_case("Slate"),
                "gta_sticks" => gta_sticks = v == "1",
                "hold_height" | "hold_height_off" => {
                    let height = HEIGHTS.iter().position(|(name, _)| name.eq_ignore_ascii_case(v));
                    if k == "hold_height_off" {
                        hold_height_off = height.unwrap_or(ORIGINAL_HOLD.0);
                    } else {
                        hold_height = height.unwrap_or(DEFAULT_HEIGHT);
                    }
                }
                "hold_distance" => {
                    hold_distance = DISTANCES
                        .iter()
                        .position(|(name, _)| name.eq_ignore_ascii_case(v))
                        .unwrap_or(DEFAULT_DISTANCE);
                }
                "left_ab" => left_ab = v == "1",
                _ => {
                    if let Some(i) = SETTINGS.iter().position(|s| s.key == k)
                        && let Some(n) = SETTINGS[i].parse(v)
                    {
                        values.set_main(i, n);
                    }
                }
            }
        }
        let mut s = Self {
            values,
            extras,
            world,
            slate,
            gta_sticks,
            hold_height_off,
            hold_height,
            hold_distance,
            left_ab,
            file,
            scope: 0,
            row: 0,
            revision: 0,
            confirm: false,
        };
        if !s.file.exists() {
            s.keep();
        }
        s
    }
    fn keep(&mut self) -> bool {
        let profiles_saved = self.values.keep();
        let mut text = format!(
            "model={}\nhandheld={}\nextras={}\ngta_sticks={}\nhold_height_off={}\nhold_height={}\nhold_distance={}\nleft_ab={}\n",
            u8::from(self.world),
            if self.slate { "Slate" } else { "Color" },
            u8::from(self.extras),
            u8::from(self.gta_sticks),
            HEIGHTS[self.hold_height_off].0,
            HEIGHTS[self.hold_height].0,
            DISTANCES[self.hold_distance].0,
            u8::from(self.left_ab)
        );
        for (i, s) in SETTINGS.iter().enumerate() {
            let _ = writeln!(text, "{}={}", s.key, s.text(self.values.main(i)));
        }
        let tmp = self.file.with_extension("ini.tmp");
        std::fs::write(&tmp, text)
            .and_then(|_| std::fs::rename(tmp, &self.file))
            .is_ok()
            && profiles_saved
    }
    pub(super) fn toggle_sticks(&mut self, app: &mut App) {
        self.gta_sticks = !self.gta_sticks;
        if !self.keep() {
            app.say("CANNOT SAVE SETTINGS");
        }
    }
    fn system(&self) -> Option<Console> {
        self.scope.checked_sub(1).map(|i| Console::ALL[i])
    }

    // The library retains the last cartridge's button layout only.
    fn active_console(app: &App) -> Option<Console> {
        app.console.filter(|_| app.screen != Screen::Library)
    }

    /// Both renderers preview the selected profile, then follow the cartridge
    /// again when Settings closes. Audio and controls stay with the running game.
    pub fn display(&self, app: &App) -> (u32, u32, f32) {
        let profile = if app.settings.is_some() {
            self.system()
        } else {
            Self::active_console(app)
        };
        let value = |i| profile.map_or_else(|| self.values.main(i), |c| self.values.of(c, i));
        (
            value(SHELL) as u32,
            value(FILTER) as u32,
            value(BRIGHT) as f32,
        )
    }

    fn panel(&mut self, app: &mut App, footer: &str) {
        let system = self.system();
        let mut lines = vec![format!(
            "Profile  {}",
            system.map_or("All systems", Console::name)
        )];
        lines.push(if self.slate {
            "Model  GBA Unhinged".into()
        } else {
            "Model  Game Boy Color".into()
        });
        for (i, s) in SETTINGS.iter().enumerate() {
            if self.slate && i == SHELL {
                lines.push("Shell  Slate".into());
                continue;
            }
            let own = system.and_then(|c| self.values.own(c, i));
            let label = ["Shell", "Filter", "Light", "Volume", "Zoom", "Close"][i];
            let v = s.text(own.unwrap_or_else(|| self.values.main(i)));
            // Fit the starred row in 25 columns without renaming saved choices.
            let v = match v.as_str() {
                "Game Boy Color LCD" => "GBC LCD",
                "Classic green (DMG)" => "DMG green",
                "Light (teal glow)" => "Teal glow",
                other => other,
            };
            lines.push(format!(
                "{}{label}  {v}",
                if own.is_some() { "*" } else { "" }
            ));
        }
        lines.push(if self.confirm {
            "Press A to set clocks".into()
        } else {
            "Set RTC".into()
        });
        let switch = |enabled| if enabled { "On" } else { "Off" };
        lines.push(format!("Pokemon extras  {}", switch(self.extras)));
        lines.push(format!("GTA sticks  {}", switch(self.gta_sticks)));
        lines.push(format!("Height (off)  {}", HEIGHTS[self.hold_height_off].0));
        lines.push(format!("Height (on)  {}", HEIGHTS[self.hold_height].0));
        lines.push(format!("Hold distance  {}", DISTANCES[self.hold_distance].0));
        lines.push(format!("L1/L2 as A/B  {}", switch(self.left_ab)));
        debug_assert_eq!(lines.len(), PANEL_ROWS);
        let footer = if footer == "CANNOT SAVE SETTINGS" {
            footer
        } else if self.row == MODEL_ROW {
            use std::sync::atomic::Ordering::Acquire;
            if !self.world
                || (super::world::LENS_ACTIVE.load(Acquire)
                    && !super::world::FULL_MODEL.load(Acquire))
            {
                "SLATE REQUIRES FULL 3D"
            } else {
                "LEFT/RIGHT  SWITCH MODEL"
            }
        } else if self.row == GTA_STICKS_ROW {
            "L3 TOGGLE / D-PAD GAME"
        } else if self.row == OFF_HEIGHT_ROW {
            "WHEN GTA STICKS IS OFF"
        } else if matches!(self.row, HEIGHT_ROW | DISTANCE_ROW) {
            "WHEN GTA STICKS IS ON"
        } else if self.row == LEFT_AB_ROW {
            "L3 + L1 FOR ORIGINAL L"
        } else if !(SHELL_ROW..=SETTINGS_START + BRIGHT).contains(&self.row) {
            footer
        } else if self.slate && self.row == SHELL_ROW {
            "SLATE HAS A FIXED FINISH"
        } else {
            let active = Self::active_console(app);
            let overridden =
                active.is_some_and(|c| self.values.own(c, self.row - SETTINGS_START).is_some());
            if system.is_none() && overridden {
                "PREVIEW  GAME HAS OVERRIDE"
            } else if system.is_some() && system != active {
                "PREVIEW  F/X USE DEFAULT"
            } else if overridden {
                "F/X  USE ALL SYSTEMS"
            } else {
                footer
            }
        };
        self.revision += 1;
        app.settings = Some(Panel {
            title: "SETTINGS".into(),
            row: self.row,
            lines,
            footer: footer.to_owned(),
            revision: self.revision,
        });
    }
    pub fn open(&mut self, app: &mut App) {
        app.notice = None;
        self.row = 0;
        // A saved filter can mask a shared edit even with no shell override.
        self.scope = Self::active_console(app)
            .filter(|&c| {
                [SHELL, FILTER, BRIGHT]
                    .iter()
                    .any(|&i| self.values.own(c, i).is_some())
            })
            .map_or(0, |c| c as usize + 1);
        self.confirm = false;
        self.panel(app, "LEFT/RIGHT     B TO EXIT");
    }
    pub fn turn(
        &mut self,
        app: &mut App,
        m: &mut Machine,
        keeper: &mut Keeper,
        keys: u16,
        reset: bool,
    ) {
        if keys & B != 0 {
            app.settings = None;
            return;
        }
        let mut footer = "LEFT/RIGHT    F/X RESET".to_owned();
        let system = self.system();
        if keys & (UP | DOWN) != 0 {
            let step = if keys & UP != 0 { PANEL_ROWS - 1 } else { 1 };
            self.row = (self.row + step) % PANEL_ROWS;
            self.confirm = false;
        } else if keys & (LEFT | RIGHT | A | START) != 0 || reset {
            let delta = if keys & LEFT != 0 { -1 } else { 1 };
            match self.row {
                0 => self.scope = (self.scope as i32 + delta).rem_euclid(7) as usize,
                MODEL_ROW => self.slate = !reset && !self.slate,
                SHELL_ROW if self.slate => return,
                RTC_ROW => {
                    if keys & (A | START) == 0 {
                        return;
                    }
                    if m.is_loaded() {
                        footer = "OPEN FROM CARTRIDGES".into();
                    } else if system.is_some_and(|c| !c.has_clocks()) {
                        footer = "NO CARTRIDGE CLOCKS".into();
                    } else if !self.confirm {
                        self.confirm = true;
                        footer = "FOR SELECTED PROFILE".into();
                    } else {
                        let list = clock::go(keeper, m, &app.data, system, true);
                        footer = format!(
                            "{} OF {} CLOCKS SET",
                            list.iter().filter(|c| c.time.is_ok()).count(),
                            list.len()
                        );
                        self.confirm = false;
                    }
                }
                EXTRAS_ROW => {
                    self.extras = !reset && !self.extras;
                    footer = "RESTART FOR PHONE TILE".into();
                }
                GTA_STICKS_ROW => self.gta_sticks = !reset && !self.gta_sticks,
                OFF_HEIGHT_ROW | HEIGHT_ROW => {
                    let (height, default) = if self.row == OFF_HEIGHT_ROW {
                        (&mut self.hold_height_off, ORIGINAL_HOLD.0)
                    } else {
                        (&mut self.hold_height, DEFAULT_HEIGHT)
                    };
                    *height = if reset {
                        default
                    } else {
                        (*height as i32 + delta).rem_euclid(HEIGHTS.len() as i32) as usize
                    };
                }
                DISTANCE_ROW => {
                    self.hold_distance = if reset {
                        DEFAULT_DISTANCE
                    } else {
                        (self.hold_distance as i32 + delta).rem_euclid(DISTANCES.len() as i32) as usize
                    };
                }
                LEFT_AB_ROW => self.left_ab = !reset && !self.left_ab,
                row => {
                    let i = row - SETTINGS_START;
                    let s = &SETTINGS[i];
                    if let Some(c) = system {
                        self.values.set(
                            c,
                            i,
                            (!reset).then(|| s.step(self.values.of(c, i), delta)),
                        );
                    } else {
                        self.values.set_main(
                            i,
                            if reset {
                                s.first
                            } else {
                                s.step(self.values.main(i), delta)
                            },
                        );
                    }
                }
            }
            if !self.keep() {
                footer = "CANNOT SAVE SETTINGS".into();
            }
        } else {
            return;
        }
        self.panel(app, &footer);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unhinged_is_a_saved_model_choice_and_preserves_color_profiles() {
        let data = crate::emu::tests::folder("win-unhinged");
        let file = data.join("settings.ini");
        std::fs::write(&file, "model=0\nshell=Royal Blue\ngta_sticks=1\n").unwrap();
        let mut app = App::new(data.clone());
        let mut prefs = Settings::read(&data);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        assert!(!prefs.slate && !prefs.world);
        prefs.values.set(Console::Gba, SHELL, Some(3.));
        prefs.open(&mut app);
        let panel = app.settings.as_ref().unwrap();
        assert_eq!(panel.lines[1], "Model  Game Boy Color");
        assert_eq!(panel.lines[2], "Shell  Royal Blue");

        // Choose the GBA profile, activate the model, then try to change its finish.
        for key in [RIGHT, RIGHT, RIGHT, DOWN, RIGHT] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
        }
        let panel = app.settings.as_ref().unwrap();
        assert_eq!(prefs.system(), Some(Console::Gba));
        assert_eq!(panel.lines[panel.row], "Model  GBA Unhinged");
        assert!(panel.footer.contains("FULL 3D"));
        for key in [DOWN, RIGHT] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
        }
        prefs.turn(&mut app, &mut m, &mut keeper, 0, true);
        let panel = app.settings.as_ref().unwrap();
        assert_eq!(panel.lines[panel.row], "Shell  Slate");
        assert!(panel.footer.contains("FIXED FINISH"));
        assert_eq!(prefs.values.own(Console::Gba, SHELL), Some(3.));
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("handheld=Slate\n")
        );

        let mut saved = Settings::read(&data);
        assert!(saved.slate && saved.gta_sticks && !saved.world);
        saved.open(&mut app);
        assert_eq!(saved.system(), None);
        assert_eq!(
            app.settings.as_ref().unwrap().lines[1],
            "Model  GBA Unhinged"
        );
        saved.turn(&mut app, &mut m, &mut keeper, DOWN, false);
        saved.turn(&mut app, &mut m, &mut keeper, 0, true);
        assert_eq!(app.settings.as_ref().unwrap().lines[2], "Shell  Royal Blue");
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("handheld=Color\n")
        );
        let restored = Settings::read(&data);
        assert!(!restored.slate && !restored.world);
        assert_eq!(restored.values.own(Console::Gba, SHELL), Some(3.));
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn controller_options_are_global_independent_and_resettable() {
        let data = crate::emu::tests::folder("win-controller-options");
        std::fs::write(data.join("settings.ini"), "model=0\nextras=1\n").unwrap();
        let mut app = App::new(data.clone());
        let mut prefs = Settings::read(&data);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        assert!(!prefs.gta_sticks && !prefs.left_ab);
        prefs.open(&mut app);

        // Change profile first. These options apply to every console.
        for key in [RIGHT, UP, A] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
        }
        assert_eq!(prefs.system(), Some(Console::Gb));
        let panel = app.settings.as_ref().unwrap();
        assert_eq!(panel.lines.len(), 15);
        assert_eq!(panel.row, 14);
        assert_eq!(panel.lines[9], "Pokemon extras  On");
        assert_eq!(panel.lines[10], "GTA sticks  Off");
        assert_eq!(panel.lines[11], "Height (off)  Original");
        assert_eq!(panel.lines[12], "Height (on)  High");
        assert_eq!(panel.lines[13], "Hold distance  32 cm");
        assert_eq!(panel.lines[14], "L1/L2 as A/B  On");
        assert!(panel.footer.contains("L3 + L1"));
        let saved = Settings::read(&data);
        assert!(saved.left_ab && !saved.gta_sticks);

        for key in [UP, UP, UP, UP, LEFT] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
        }
        let saved = Settings::read(&data);
        assert!(saved.gta_sticks && saved.left_ab);
        assert!(saved.extras && !saved.world);
        assert_eq!(app.settings.as_ref().unwrap().lines[10], "GTA sticks  On");
        assert!(app.settings.as_ref().unwrap().footer.contains("L3"));

        prefs.turn(&mut app, &mut m, &mut keeper, 0, true);
        assert!(!prefs.gta_sticks && prefs.left_ab);
        for _ in 0..4 {
            prefs.turn(&mut app, &mut m, &mut keeper, DOWN, false);
        }
        prefs.turn(&mut app, &mut m, &mut keeper, 0, true);
        prefs.turn(&mut app, &mut m, &mut keeper, DOWN, false);
        assert_eq!(app.settings.as_ref().unwrap().row, 0);
        let saved = Settings::read(&data);
        assert!(!saved.gta_sticks && !saved.left_ab);
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn hold_height_cycles_to_eye_level_persists_and_resets() {
        let data = crate::emu::tests::folder("win-hold-height");
        std::fs::write(
            data.join("settings.ini"),
            "hold_height=unknown\ngta_sticks=1\nleft_ab=1\n",
        )
        .unwrap();
        let mut app = App::new(data.clone());
        let mut prefs = Settings::read(&data);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        assert_eq!(prefs.hold_height, DEFAULT_HEIGHT);
        prefs.open(&mut app);
        for key in [RIGHT, UP, UP, UP] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
        }
        for (key, want) in [
            (RIGHT, "Eye level"),
            (RIGHT, "Original"),
            (RIGHT, "Low"),
            (RIGHT, "Medium"),
            (RIGHT, "High"),
            (RIGHT, "Eye level"),
            (RIGHT, "Original"),
            (LEFT, "Eye level"),
        ] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
            let panel = app.settings.as_ref().unwrap();
            assert_eq!(panel.row, HEIGHT_ROW);
            assert_eq!(panel.lines[HEIGHT_ROW], format!("Height (on)  {want}"));
            assert!(panel.footer.contains("GTA STICKS"));
            let saved = Settings::read(&data);
            assert!(saved.gta_sticks && saved.left_ab);
            assert_eq!(HEIGHTS[saved.hold_height].0, want);
        }
        prefs.turn(&mut app, &mut m, &mut keeper, 0, true);
        assert_eq!(Settings::read(&data).hold_height, DEFAULT_HEIGHT);
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn close_up_height_is_independent_and_survives_l3_and_reopening() {
        let data = crate::emu::tests::folder("win-height-off");
        let file = data.join("settings.ini");
        for value in ["", "hold_height_off=unknown\n"] {
            let text = format!("hold_height=Medium\nhold_distance=40 cm\ngta_sticks=0\n{value}");
            std::fs::write(&file, text).unwrap();
            assert_eq!(Settings::read(&data).hold_height_off, ORIGINAL_HOLD.0);
        }
        let mut app = App::new(data.clone());
        let mut prefs = Settings::read(&data);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        prefs.open(&mut app);
        for key in [RIGHT, UP, UP, UP, UP] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
        }
        for (key, want) in [
            (LEFT, "Eye level"), (RIGHT, "Original"), (RIGHT, "Low"),
            (RIGHT, "Medium"), (RIGHT, "High"), (RIGHT, "Eye level"),
        ] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
            let panel = app.settings.as_ref().unwrap();
            assert_eq!(panel.row, OFF_HEIGHT_ROW);
            assert_eq!(panel.lines[OFF_HEIGHT_ROW], format!("Height (off)  {want}"));
            assert_eq!(panel.footer, "WHEN GTA STICKS IS OFF");
            assert!(panel.lines.iter().all(|line| line.len() <= 25));
            let saved = Settings::read(&data);
            assert!(!saved.gta_sticks);
            assert_eq!(HEIGHTS[saved.hold_height_off].0, want);
            assert_eq!(HEIGHTS[saved.hold_height].0, "Medium");
            assert_eq!(DISTANCES[saved.hold_distance].0, "40 cm");
        }
        prefs.toggle_sticks(&mut app);
        prefs.toggle_sticks(&mut app);
        assert_eq!(HEIGHTS[Settings::read(&data).hold_height_off].0, "Eye level");
        prefs.turn(&mut app, &mut m, &mut keeper, 0, true);
        let saved = Settings::read(&data);
        assert_eq!(saved.hold_height_off, ORIGINAL_HOLD.0);
        assert_eq!(HEIGHTS[saved.hold_height].0, "Medium");
        assert_eq!(DISTANCES[saved.hold_distance].0, "40 cm");
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn hold_distance_wraps_persists_and_resets_without_changing_height() {
        let data = crate::emu::tests::folder("win-hold-distance");
        let file = data.join("settings.ini");
        for value in ["", "hold_distance=unknown\n"] {
            std::fs::write(&file, format!("hold_height=Eye level\ngta_sticks=1\nleft_ab=1\n{value}")).unwrap();
            assert_eq!(Settings::read(&data).hold_distance, DEFAULT_DISTANCE);
        }
        let mut prefs = Settings::read(&data);
        let mut app = App::new(data.clone());
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        prefs.open(&mut app);
        for key in [RIGHT, UP, UP] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
        }
        for (key, want) in [
            (RIGHT, "36 cm"), (RIGHT, "40 cm"), (RIGHT, "24 cm"), (LEFT, "40 cm"),
            (LEFT, "36 cm"), (LEFT, "32 cm"), (LEFT, "28 cm"), (LEFT, "24 cm"),
        ] {
            prefs.turn(&mut app, &mut m, &mut keeper, key, false);
            let panel = app.settings.as_ref().unwrap();
            assert_eq!(panel.row, DISTANCE_ROW);
            assert_eq!(panel.lines[DISTANCE_ROW], format!("Hold distance  {want}"));
            assert!(panel.footer.contains("GTA STICKS"));
            let saved = Settings::read(&data);
            assert_eq!(DISTANCES[saved.hold_distance].0, want);
            assert_eq!(HEIGHTS[saved.hold_height].0, "Eye level");
            assert!(saved.gta_sticks && saved.left_ab);
        }
        prefs.turn(&mut app, &mut m, &mut keeper, 0, true);
        assert_eq!(Settings::read(&data).hold_distance, DEFAULT_DISTANCE);
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn controller_hint_does_not_hide_save_errors() {
        let data = crate::emu::tests::folder("win-controller-save");
        let mut app = App::new(data.clone());
        let mut prefs = Settings::read(&data);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        prefs.open(&mut app);
        std::fs::create_dir(data.join("settings.ini.tmp")).unwrap();
        for _ in 0..5 {
            prefs.turn(&mut app, &mut m, &mut keeper, UP, false);
            prefs.turn(&mut app, &mut m, &mut keeper, RIGHT, false);
            assert_eq!(
                app.settings.as_ref().unwrap().footer,
                "CANNOT SAVE SETTINGS"
            );
        }
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn library_and_inactive_profiles_preview_the_visible_shell() {
        let data = crate::emu::tests::folder("win-shell-preview");
        let mut a = App::new(data.clone());
        let mut prefs = Settings::read(&data);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        // A cartridge has been unloaded but still determines the physical keys.
        a.console = Some(Console::Gba);
        prefs.values.console = a.console;
        prefs.values.set_main(SHELL, 18.);
        prefs.values.set(Console::Gba, SHELL, Some(3.));
        assert_eq!(prefs.display(&a).0, 18);
        prefs.open(&mut a);
        assert_eq!(prefs.system(), None);
        for key in [RIGHT, RIGHT, RIGHT] {
            prefs.turn(&mut a, &mut m, &mut keeper, key, false);
        }
        assert_eq!(prefs.system(), Some(Console::Gba));
        assert_eq!(prefs.display(&a).0, 3);
        prefs.turn(&mut a, &mut m, &mut keeper, B, false);
        assert_eq!(prefs.display(&a).0, 18);
        a.screen = Screen::Playing;
        assert_eq!(prefs.display(&a).0, 3);
        a.console = Some(Console::Gbc);
        assert_eq!(prefs.display(&a).0, 18);
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn failed_profile_save_is_reported_and_retried() {
        let data = crate::emu::tests::folder("win-profile-retry");
        let mut prefs = Settings::read(&data);
        prefs.values.set(Console::Gba, SHELL, Some(3.));
        assert!(prefs.keep());
        let blocked = data.join("consoles.tmp");
        std::fs::create_dir(&blocked).unwrap();
        prefs.values.set(Console::Gba, SHELL, Some(8.));
        assert!(!prefs.keep());
        assert_eq!(
            Settings::read(&data).values.own(Console::Gba, SHELL),
            Some(3.)
        );
        std::fs::remove_dir(blocked).unwrap();
        assert!(prefs.keep());
        assert_eq!(
            Settings::read(&data).values.own(Console::Gba, SHELL),
            Some(8.)
        );
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn profiles_round_trip() {
        let data = crate::emu::tests::folder("win-prefs");
        let mut app = App::new(data.clone());
        let mut prefs = Settings::read(&data);
        let mut m = Machine::silent(data.clone());
        let mut keeper = Keeper::new(data.clone());
        prefs.open(&mut app);
        if let Some(dir) = std::env::var_os("DG_PREVIEW") {
            let mut lcd = crate::screen::Lcd::default();
            lcd.compose(&app);
            std::fs::write(Path::new(&dir).join("settings.rgba"), lcd.rgba).unwrap();
        }
        for k in [RIGHT, DOWN, DOWN, RIGHT, B] {
            prefs.turn(&mut app, &mut m, &mut keeper, k, false);
        }
        assert!(app.settings.is_none());
        let v = Settings::read(&data).values;
        assert_eq!(v.own(Console::Gb, SHELL), Some(1.));
        assert_eq!(v.main(SHELL), 0.);
        let _ = std::fs::remove_dir_all(data);
    }
}
