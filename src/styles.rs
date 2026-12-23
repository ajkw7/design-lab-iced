//! Named custom styles, kept in a JSON file in the user's settings
//! directory.

use crate::{Material, Param};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// The file format this build writes. Raise it for any change to the file,
/// new presets and sliders included: an older build then leaves the file
/// alone, or keeps a copy, instead of dropping what it does not know.
const VERSION: u64 = 1;

/// The sliders that differ from the preset, and their values.
pub type Edits = BTreeMap<Param, f32>;

/// A preset plus slider edits. Everything else comes from the preset, so a
/// saved style has a dark and a light version too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedStyle {
    pub name: String,
    pub preset: Material,
    pub edits: Edits,
}

#[derive(Serialize, Deserialize)]
struct Contents {
    version: u64,
    styles: Vec<SavedStyle>,
}

fn parse(bytes: &[u8]) -> Result<Vec<SavedStyle>, String> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|err| format!("it is damaged: {err}"))?;
    match value.get("version").and_then(serde_json::Value::as_u64) {
        Some(VERSION) => {}
        Some(version) if version > VERSION => {
            return Err("it was written by a newer version of this program".into());
        }
        _ => return Err("it is damaged: no valid version number".into()),
    }
    let contents: Contents =
        serde_json::from_value(value).map_err(|err| format!("it is damaged: {err}"))?;
    let mut styles = contents.styles;
    // The file may have been edited by hand.
    for (param, value) in styles.iter_mut().flat_map(|style| &mut style.edits) {
        let range = param.range();
        *value = value.clamp(*range.start(), *range.end());
    }
    Ok(styles)
}

/// The saved styles, and the file they are in.
#[derive(Default)]
pub struct Library {
    /// `None` if there is nowhere to save.
    path: Option<PathBuf>,
    pub styles: Vec<SavedStyle>,
    /// What the user should know about the last read or write, if anything.
    pub notice: Option<String>,
}

impl Library {
    /// Reads `path`. A missing file is an empty library; an unusable one is
    /// left as it is and explained in `notice`.
    pub fn open(path: Option<PathBuf>) -> Self {
        let mut library = Self {
            path,
            ..Self::default()
        };
        let Some(path) = &library.path else {
            return library;
        };
        let result = match std::fs::read(path) {
            Ok(bytes) => parse(&bytes),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(err) => Err(err.to_string()),
        };
        match result {
            Ok(styles) => library.styles = styles,
            Err(reason) => {
                library.notice = Some(format!(
                    "Saved styles were not loaded from {}: {reason}. The file is copied before anything new is saved.",
                    path.display()
                ));
            }
        }
        library
    }

    /// Adds `style`, or replaces the one with the same name.
    pub fn save(&mut self, style: SavedStyle) -> bool {
        self.change(
            |styles| match styles.iter_mut().find(|s| s.name == style.name) {
                Some(existing) => *existing = style,
                None => styles.push(style),
            },
        )
    }

    pub fn delete(&mut self, name: &str) -> bool {
        self.change(|styles| styles.retain(|s| s.name != name))
    }

    /// Applies `change` and writes the file, or explains in `notice` why
    /// nothing was changed.
    fn change(&mut self, change: impl FnOnce(&mut Vec<SavedStyle>)) -> bool {
        match self.try_change(change) {
            Ok(copy) => {
                self.notice = copy
                    .map(|copy| format!("The previous styles file was kept as {}", copy.display()));
                true
            }
            Err(err) => {
                self.notice = Some(format!("The styles file was not changed: {err}"));
                false
            }
        }
    }

    /// Returns where the file's old contents went, if they were unusable.
    fn try_change(
        &mut self,
        change: impl FnOnce(&mut Vec<SavedStyle>),
    ) -> io::Result<Option<PathBuf>> {
        let path = self.path.as_deref().ok_or_else(|| {
            io::Error::new(ErrorKind::NotFound, "no settings directory was found")
        })?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Start from the file as it is now: another window may have added to it.
        let (mut styles, copy) = match std::fs::read(path) {
            Ok(bytes) => match parse(&bytes) {
                Ok(styles) => (styles, None),
                Err(_) => (self.styles.clone(), Some(keep_copy(path, &bytes)?)),
            },
            Err(err) if err.kind() == ErrorKind::NotFound => (self.styles.clone(), None),
            Err(err) => return Err(err),
        };
        change(&mut styles);
        let contents = Contents {
            version: VERSION,
            styles,
        };
        write_atomically(path, &serde_json::to_vec_pretty(&contents)?)?;
        self.styles = contents.styles;
        Ok(copy)
    }
}

/// `path` with `suffix` added to the file name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
}

/// Writes `bytes` to the first free `<path>.bak`, `<path>.bak2`, ...
fn keep_copy(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let mut number = 1;
    loop {
        let suffix = if number == 1 {
            ".bak".into()
        } else {
            format!(".bak{number}")
        };
        let copy = with_suffix(path, &suffix);
        match OpenOptions::new().write(true).create_new(true).open(&copy) {
            Ok(file) => return fill(file, &copy, bytes).map(|()| copy),
            Err(err) if err.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(err) => return Err(err),
        }
    }
}

/// Replaces `path` through a complete temporary file next to it, so a crash
/// part-way leaves the old contents.
fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // Follow a symlink to the real file, rather than replacing the link.
    let target = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let temp = with_suffix(&target, &format!(".{}.tmp", std::process::id()));
    fill(File::create(&temp)?, &temp, bytes)?;
    std::fs::rename(&temp, &target).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

/// Writes all of `bytes` to the new `file` at `path`, or removes it.
fn fill(mut file: File, path: &Path, bytes: &[u8]) -> io::Result<()> {
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    result.inspect_err(|_| {
        let _ = std::fs::remove_file(path);
    })
}

/// Where the styles are kept on this platform.
pub fn default_path() -> Option<PathBuf> {
    let dir = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let settings = if cfg!(windows) {
        dir("APPDATA")?
    } else if cfg!(target_os = "macos") {
        dir("HOME")?.join("Library/Application Support")
    } else {
        dir("XDG_CONFIG_HOME").or_else(|| Some(dir("HOME")?.join(".config")))?
    };
    Some(settings.join("design-lab-iced").join("styles.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("design_lab_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("styles.json")
    }

    fn style(name: &str, radius: f32) -> SavedStyle {
        let edits = Edits::from([(Param::Radius, radius), (Param::Opacity, 0.35)]);
        SavedStyle {
            name: name.into(),
            preset: Material::MacOs,
            edits,
        }
    }

    #[test]
    fn styles_survive_a_restart_and_a_second_window() {
        let path = temp_file("restart");
        let mut first = Library::open(Some(path.clone()));
        let mut second = Library::open(Some(path.clone()));
        assert!(first.save(style("a", 1.0)) && second.save(style("b", 2.0)));
        assert!(first.save(style("a", 3.0)));

        let reopened = Library::open(Some(path.clone()));
        assert_eq!(reopened.styles, [style("a", 3.0), style("b", 2.0)]);
        assert_eq!(reopened.notice, None);

        assert!(first.delete("a"));
        assert_eq!(Library::open(Some(path.clone())).styles, [style("b", 2.0)]);
        // No copies and no temporary files.
        let dir = path.parent().unwrap();
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_unusable_file_is_kept_as_a_copy_before_it_is_replaced() {
        let path = temp_file("unusable");
        let unusable = [
            (".bak", r#"{"version":1,"styles":[{"na"#),
            (".bak2", r#"{"version":2,"styles":[],"new":1}"#),
            (
                ".bak3",
                r#"{"version":1,"styles":[{"name":"a","preset":"plaid","edits":{}}]}"#,
            ),
        ];
        for (suffix, contents) in unusable {
            std::fs::write(&path, contents).unwrap();
            let mut library = Library::open(Some(path.clone()));
            assert!(library.styles.is_empty() && library.notice.is_some());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), contents);

            assert!(library.save(style("a", 1.0)));
            let copy = with_suffix(&path, suffix);
            assert_eq!(std::fs::read_to_string(&copy).unwrap(), contents);
            assert_eq!(Library::open(Some(path.clone())).styles, [style("a", 1.0)]);
        }
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn a_failed_write_is_reported_and_changes_nothing() {
        let path = temp_file("failed");
        std::fs::create_dir(&path).unwrap();
        let mut library = Library::open(Some(path.clone()));
        assert!(!library.save(style("a", 1.0)));
        assert!(library.styles.is_empty() && library.notice.is_some());
        std::fs::remove_dir_all(path.parent().unwrap()).ok();

        assert!(!Library::open(None).save(style("a", 1.0)));
    }

    /// Files from this version must stay readable.
    #[test]
    fn the_file_format_is_stable_and_values_are_kept_in_range() {
        let file = br#"{"version":1,"styles":[{"name":"x","preset":"mac_os","edits":
            {"opacity":0.35,"border_w":99,"shadow_alpha":-1,"tint_hue":10.5}}]}"#;
        let styles = parse(file).unwrap();
        assert_eq!(styles[0].preset, Material::MacOs);
        let expected = [
            (Param::Opacity, 0.35),
            (Param::BorderW, 8.0),
            (Param::ShadowAlpha, 0.0),
            (Param::TintHue, 10.5),
        ];
        assert_eq!(styles[0].edits, Edits::from(expected));
    }
}
