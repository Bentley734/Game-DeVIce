//! Up to version 0.5.0 the mod was called Digamma GBC, and its folder `digamma-gbc`. PengVIn files a mod's data and settings under
//! the name of its folder, so what the player has under the old one is brought along here, before anything reads it.

use std::path::{Path, PathBuf};
use std::{fs, io};

const OLD: &str = "digamma-gbc";

/// The old version is still in the mods folder and switched on, so PengVIn starts it too. `data` is this mod's own data folder,
/// `<mods>/.pengvin/data/<name of its folder>`.
pub fn old_one_runs(data: &Path) -> bool {
    let Some(mods) = data.ancestors().nth(3).filter(|_| !data.ends_with(OLD)) else { return false };
    let on = |file: &Path, name: &str| {
        let text = fs::read_to_string(file).ok()?;
        let value = text.lines().filter_map(|l| l.split_once('=')).find(|(key, _)| key.trim().trim_matches('"') == name)?.1;
        Some(value.trim() == "true")
    };
    let manifest = mods.join(OLD).join("mod.toml");
    // What the player switched counts, else what the mod came with.
    manifest.is_file() && on(&mods.join(".pengvin/state.toml"), OLD).or_else(|| on(&manifest, "enabled")) == Some(true)
}

/// Moves the old version's cartridges, saves and settings to this one's place. What is there already stays as it is. Returns the
/// data folder to use: `data`, or the old one if it can't be moved.
pub fn bring(data: PathBuf, log: impl Fn(&str)) -> PathBuf {
    let old = data.with_file_name(OLD);
    if data.ends_with(OLD) {
        return data;
    }
    let settings = |of: &Path| Some(of.ancestors().nth(2)?.join("config").join(of.file_name()?).with_extension("toml"));
    if let (Some(from), Some(to)) = (settings(&old), settings(&data))
        && from.is_file()
        && !to.exists()
    {
        match fs::rename(&from, &to) {
            Ok(()) => log("the settings of the old version, Digamma GBC, are here now"),
            Err(why) => log(&format!("can't bring the settings of the old version along: {why}")),
        }
    }
    if !old.is_dir() {
        return data;
    }
    let link = || io::Error::other("it's a link to another folder");
    match if old.is_symlink() { Err(link()) } else { join(&old, &data) } {
        Ok(()) => log("the cartridges and saves of the old version, Digamma GBC, are here now"),
        Err(why) => {
            log(&format!("can't bring all of the old version's cartridges and saves along from {}: {why}", old.display()));
            if fs::read_dir(&data).is_ok_and(|mut d| d.next().is_none()) {
                return old;
            }
        }
    }
    data
}

/// Moves what is in the folder `from` to `to`. A link moves as one; what it leads to stays where it is.
fn join(from: &Path, to: &Path) -> io::Result<()> {
    // Takes the place of an empty folder, like the one PengVIn has just made, in one go.
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let place = to.join(entry.file_name());
        if entry.file_type()?.is_dir() && place.is_dir() {
            join(&entry.path(), &place)?;
        } else if place.symlink_metadata().is_err() {
            fs::rename(entry.path(), place)?;
        }
    }
    // Goes away once nothing is left in it.
    let _ = fs::remove_dir(from);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A mods folder of its own; `files` are paths in it with what's in them, a path that ends with `/` is an empty folder.
    struct Mods(PathBuf);

    impl Mods {
        fn new(name: &str, files: &[(&str, &str)]) -> Self {
            let mods = Self(std::env::temp_dir().join(format!("game-device-moved-{name}-{}", std::process::id())));
            let _ = fs::remove_dir_all(&mods.0);
            for (path, text) in files {
                let path = mods.0.join(path);
                if text.is_empty() {
                    fs::create_dir_all(path).unwrap();
                } else {
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(path, text).unwrap();
                }
            }
            mods
        }
        fn data(&self) -> PathBuf {
            self.0.join(".pengvin/data/game-device")
        }
        fn bring(&self) -> PathBuf {
            bring(self.data(), |_| {})
        }
        /// Everything in the mods folder, folders with a `/` at the end.
        fn all(&self) -> Vec<String> {
            fn walk(at: &Path, root: &Path, all: &mut Vec<String>) {
                for e in fs::read_dir(at).unwrap().map(|e| e.unwrap().path()) {
                    let name = e.strip_prefix(root).unwrap().to_str().unwrap().to_owned();
                    if e.is_dir() {
                        all.push(name + "/");
                        walk(&e, root, all);
                    } else {
                        all.push(format!("{name}: {}", fs::read_to_string(&e).unwrap()));
                    }
                }
            }
            let mut all = Vec::new();
            walk(&self.0, &self.0, &mut all);
            all.sort();
            all
        }
    }

    impl Drop for Mods {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const OLD_ONES: [(&str, &str); 6] = [
        (".pengvin/config/digamma-gbc.toml", "shell = 3"),
        (".pengvin/data/digamma-gbc/last", "GBC/Crystal.gbc"),
        (".pengvin/data/digamma-gbc/roms/GBC/Crystal.gbc", "cartridge"),
        (".pengvin/data/digamma-gbc/roms/NES", ""),
        (".pengvin/data/digamma-gbc/saves/GBC/Crystal.gbc.sav", "8 badges"),
        (".pengvin/data/digamma-gbc/states/GBC/Crystal.gbc.state", "in Goldenrod"),
    ];

    #[test]
    fn everything_comes_along_once() {
        // PengVIn makes the new folder before the mod starts.
        let mods = Mods::new("all", &[&OLD_ONES[..], &[(".pengvin/data/game-device", "")]].concat());
        let there = mods.all().iter().filter(|p| !p.contains("game-device")).map(|p| p.replace("digamma-gbc", "game-device")).collect::<Vec<_>>();
        assert_eq!(mods.bring(), mods.data());
        assert_eq!(mods.all(), there, "all of it, under the new name and nowhere else");
        fs::write(mods.data().join("saves/GBC/Crystal.gbc.sav"), "16 badges").unwrap();
        let now = mods.all();
        assert_eq!(mods.bring(), mods.data());
        assert_eq!(mods.all(), now, "the next start changes nothing");
    }

    #[test]
    fn nothing_is_replaced() {
        let new = [
            (".pengvin/config/game-device.toml", "shell = 7"),
            (".pengvin/data/game-device/roms/GBC", ""),
            (".pengvin/data/game-device/roms/SNES/Kart.sfc", "racing"),
            (".pengvin/data/game-device/saves/GBC/Crystal.gbc.sav", "new game"),
        ];
        let mods = Mods::new("both", &[&OLD_ONES[..], &new[..]].concat());
        assert_eq!(mods.bring(), mods.data());
        let left = |path: &str| fs::read_to_string(mods.0.join(path)).ok();
        for (path, text) in [
            // As it was, and the old one still in its place.
            (".pengvin/config/game-device.toml", "shell = 7"),
            (".pengvin/config/digamma-gbc.toml", "shell = 3"),
            (".pengvin/data/game-device/saves/GBC/Crystal.gbc.sav", "new game"),
            (".pengvin/data/digamma-gbc/saves/GBC/Crystal.gbc.sav", "8 badges"),
            (".pengvin/data/game-device/roms/SNES/Kart.sfc", "racing"),
            // Brought along.
            (".pengvin/data/game-device/last", "GBC/Crystal.gbc"),
            (".pengvin/data/game-device/roms/GBC/Crystal.gbc", "cartridge"),
            (".pengvin/data/game-device/states/GBC/Crystal.gbc.state", "in Goldenrod"),
        ] {
            assert_eq!(left(path).as_deref(), Some(text), "{path}");
        }
        assert!(!mods.0.join(".pengvin/data/digamma-gbc/roms").exists());
    }

    #[test]
    fn without_an_old_version_nothing_happens() {
        let mods = Mods::new("fresh", &[(".pengvin/data/game-device", ""), (".pengvin/config/vise.toml", "a = 1")]);
        let now = mods.all();
        assert_eq!(mods.bring(), mods.data());
        assert_eq!(mods.all(), now);
        // Nor when the player keeps it in a folder with the old name.
        let mods = Mods::new("named", &OLD_ONES);
        let (now, own) = (mods.all(), mods.0.join(".pengvin/data/digamma-gbc"));
        assert_eq!(bring(own.clone(), |_| {}), own);
        assert_eq!(mods.all(), now);
    }

    #[test]
    fn what_cannot_be_moved_is_used_where_it_is() {
        let mods = Mods::new("locked", &[&OLD_ONES[..], &[(".pengvin/data/game-device", "")]].concat());
        let old = mods.0.join(".pengvin/data/digamma-gbc");
        let allow = |mode| [old.parent().unwrap(), &old].map(|d| fs::set_permissions(d, fs::Permissions::from_mode(mode)).unwrap());
        allow(0o555);
        let used = mods.bring();
        allow(0o755);
        assert_eq!(used, old);
        assert_eq!(fs::read_to_string(used.join("saves/GBC/Crystal.gbc.sav")).unwrap(), "8 badges");
    }

    #[test]
    fn linked_folders_keep_their_files() {
        use std::os::unix::fs::symlink;
        let collection = ("collection/GBC/Crystal.gbc", "cartridge");
        for (name, new, linked) in [("link", (".pengvin/data/game-device", ""), true), ("linkkept", (".pengvin/data/game-device/roms/NES", ""), false)] {
            let mods = Mods::new(name, &[collection, (".pengvin/data/digamma-gbc/last", "GBC/Crystal.gbc"), new]);
            symlink(mods.0.join("collection"), mods.0.join(".pengvin/data/digamma-gbc/roms")).unwrap();
            assert_eq!(mods.bring(), mods.data());
            assert_eq!(mods.data().join("roms").is_symlink(), linked, "the link comes along unless there's a folder already");
            assert!(mods.data().join("last").is_file() && mods.0.join(collection.0).is_file());
        }
        // The whole data folder is a link.
        let mods = Mods::new("linkall", &[("elsewhere/roms/GBC/Crystal.gbc", "cartridge"), (".pengvin/data/game-device", "")]);
        let old = mods.0.join(".pengvin/data/digamma-gbc");
        symlink(mods.0.join("elsewhere"), &old).unwrap();
        assert_eq!(mods.bring(), old);
        assert!(mods.0.join("elsewhere/roms/GBC/Crystal.gbc").is_file());
    }

    #[test]
    fn an_old_version_that_still_runs_is_noticed() {
        let on = ("digamma-gbc/mod.toml", "name = \"Digamma GBC\"\nabi = \"1.7\"\nenabled = true\n");
        let off = ("digamma-gbc/mod.toml", "name = \"Digamma GBC\"\nenabled = false\n");
        let state = |text| (".pengvin/state.toml", text);
        for (files, runs) in [
            (vec![], false),
            (vec![state("[enabled]\ndigamma-gbc = true\n")], false),
            (vec![on], true),
            (vec![off], false),
            (vec![on, state("[enabled]\nvise = false\n")], true),
            (vec![on, state("[enabled]\ndigamma-gbc = false\nvise = true\n")], false),
            (vec![off, state("[enabled]\nvise = false\n\"digamma-gbc\" = true\n")], true),
        ] {
            let mods = Mods::new("runs", &files);
            assert_eq!(old_one_runs(&mods.data()), runs, "{files:?}");
        }
        let mods = Mods::new("itself", &[on]);
        assert!(!old_one_runs(&mods.0.join(".pengvin/data/digamma-gbc")), "that's this mod in a folder with the old name");
    }
}
