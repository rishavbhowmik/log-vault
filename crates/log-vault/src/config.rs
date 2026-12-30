//! The optional `config.toml`. See docs/manual.md, "Config file".

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;
use serde::Deserialize;

/// The colours the options screen steps through, as written in the file.
pub const COLORS: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "gray",
    "darkgray",
    "lightred",
    "lightgreen",
    "lightyellow",
    "lightblue",
    "lightmagenta",
    "lightcyan",
    "white",
];

/// Ctrl + these letters already do something (or are how a terminal sends
/// Tab, Enter and Backspace), so they can't be given to an action of [`KeySet`].
const TAKEN: &str = "qfaekjimh";

/// Letters NAV mode already uses, so the search key can't be one of them.
const NAV_LETTERS: &str = "rgouhl";

/// Checks a letter for the search key: one plain letter, pressed in NAV mode.
///
/// # Errors
/// Says why it can't be used.
pub fn search_key(letter: char) -> Result<char, String> {
    if !letter.is_ascii_lowercase() {
        Err("The search key must be one letter, a to z".into())
    } else if NAV_LETTERS.contains(letter) {
        Err(format!("{letter} is already used"))
    } else {
        Ok(letter)
    }
}

/// Which long text continues on the next row instead of being cut with `…`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent on/off settings, one per key of [wrap]"
)]
pub struct Wrap {
    pub blocks: bool,
    pub focused_block: bool,
    /// Page names in the titles of the boxes.
    pub titles: bool,
    /// Names in the pages list.
    pub pages_list: bool,
}

/// The key held down with the letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Ctrl,
    Alt,
    /// The Cmd key of a Mac (Super or Win elsewhere). It only reaches the
    /// app in terminals that report it.
    Cmd,
}

/// A key for an action: Ctrl, Alt or Cmd plus a letter or `]`. Cmd may have
/// Shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBind {
    pub modifier: Modifier,
    pub shift: bool,
    pub letter: char,
}

impl KeyBind {
    /// Always undo and redo as well, where the terminal sends them.
    pub const CMD_UNDO: Self = Self::new(Modifier::Cmd, false, 'z');
    pub const CMD_REDO: Self = Self::new(Modifier::Cmd, true, 'z');

    const fn new(modifier: Modifier, shift: bool, letter: char) -> Self {
        Self {
            modifier,
            shift,
            letter,
        }
    }

    const fn ctrl(letter: char) -> Self {
        Self::new(Modifier::Ctrl, false, letter)
    }

    /// Reads `ctrl-z`, `alt-z`, `cmd-z` or `cmd-shift-z`.
    ///
    /// # Errors
    /// Says what is wrong with it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let lower = text.trim().to_lowercase();
        let mut parts: Vec<&str> = lower.split('-').collect();
        let letter = parts.pop().unwrap_or("");
        let (modifier, shift) = match parts[..] {
            ["ctrl"] => (Modifier::Ctrl, false),
            ["alt"] => (Modifier::Alt, false),
            ["cmd"] => (Modifier::Cmd, false),
            ["cmd", "shift"] => (Modifier::Cmd, true),
            _ => {
                return Err(format!(
                    "\"{text}\" is not a key like ctrl-z, alt-z, cmd-z or cmd-shift-z"
                ));
            }
        };
        let mut letters = letter.chars();
        match (letters.next(), letters.next()) {
            (Some(letter), None) if letter.is_ascii_lowercase() || letter == ']' => {
                Self::new(modifier, shift, letter).allowed()
            }
            _ => Err(format!("\"{text}\" must end in one letter")),
        }
    }

    /// The modifier, Shift and letter of a key press, if it is a letter or `]`
    /// with exactly one of Ctrl, Alt and Cmd.
    fn read(key: KeyEvent) -> Option<Self> {
        let KeyCode::Char(c) = key.code else {
            return None;
        };
        let modifier = match key.modifiers.difference(KeyModifiers::SHIFT) {
            KeyModifiers::CONTROL => Modifier::Ctrl,
            KeyModifiers::ALT => Modifier::Alt,
            KeyModifiers::SUPER => Modifier::Cmd,
            _ => return None,
        };
        // Terminals send Ctrl-] as Ctrl-5.
        let c = if (c, modifier) == ('5', Modifier::Ctrl) {
            ']'
        } else {
            c
        };
        // Shift comes as a modifier or as a capital letter, by terminal.
        let shift = key.modifiers.contains(KeyModifiers::SHIFT) || c.is_ascii_uppercase();
        (c.is_ascii_alphabetic() || c == ']')
            .then(|| Self::new(modifier, shift, c.to_ascii_lowercase()))
    }

    /// The key that was pressed, if it can be used for an action.
    ///
    /// # Errors
    /// Says why it can't.
    pub fn pressed(key: KeyEvent) -> Result<Self, String> {
        match Self::read(key) {
            // Many terminals send the same for Ctrl-Z and Ctrl-Shift-Z.
            Some(bind) if bind.shift && bind.modifier != Modifier::Cmd => {
                Err("Shift only works together with Cmd".into())
            }
            Some(bind) => bind.allowed(),
            None => Err("Use Ctrl, Alt or Cmd with a letter".into()),
        }
    }

    fn allowed(self) -> Result<Self, String> {
        if self.modifier == Modifier::Ctrl && TAKEN.contains(self.letter) {
            return Err(already_used(self));
        }
        Ok(self)
    }

    #[must_use]
    pub fn matches(self, key: KeyEvent) -> bool {
        Self::read(key) == Some(self)
    }

    /// As shown on screen: `Ctrl-Z`, `Cmd-Shift-Z`.
    #[must_use]
    pub fn label(self) -> String {
        let modifier = match self.modifier {
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Cmd => "Cmd",
        };
        let shift = if self.shift { "Shift-" } else { "" };
        format!("{modifier}-{shift}{}", self.letter.to_ascii_uppercase())
    }
}

/// As written in the file: `ctrl-z`.
impl fmt::Display for KeyBind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.label().to_lowercase())
    }
}

/// The keys that can be changed, one per action. No two are the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySet {
    pub undo: KeyBind,
    pub redo: KeyBind,
    pub copy: KeyBind,
    pub cut: KeyBind,
    pub paste: KeyBind,
    /// Moves a block to its next task state.
    pub task: KeyBind,
    /// Opens the link in the block, or a list of its links.
    pub open_link: KeyBind,
    /// Opens the block alone, in a block view.
    pub open_block: KeyBind,
    /// Back to the previous page.
    pub back: KeyBind,
}

impl KeySet {
    /// Every key with its name in `[keys]`, in the order of the options screen.
    pub fn slots(&mut self) -> [(&'static str, &mut KeyBind); 9] {
        [
            ("undo", &mut self.undo),
            ("redo", &mut self.redo),
            ("copy", &mut self.copy),
            ("cut", &mut self.cut),
            ("paste", &mut self.paste),
            ("task", &mut self.task),
            ("open_link", &mut self.open_link),
            ("open_block", &mut self.open_block),
            ("back", &mut self.back),
        ]
    }

    /// The same keys, if no two actions share one.
    ///
    /// # Errors
    /// Says which key is used twice.
    pub fn checked(mut self) -> Result<Self, String> {
        let keys = self.slots().map(|(_, key)| *key);
        let twice = (1..keys.len()).find(|&i| keys[..i].contains(&keys[i]));
        match twice {
            Some(i) => Err(already_used(keys[i])),
            None => Ok(self),
        }
    }
}

fn already_used(key: KeyBind) -> String {
    format!("{} is already used", key.label())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub editor_width_percent: u16,
    pub accent: Color,
    pub border: Color,
    pub error: Color,
    pub wrap: Wrap,
    pub keys: KeySet,
    /// Task tracking: the task key and the box with the states.
    pub tasks: bool,
    /// A left click on a link asks to open it. If not, it only places the
    /// cursor.
    pub left_click_asks: bool,
    /// The letter that opens search in NAV mode.
    pub search: char,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            editor_width_percent: 66,
            accent: Color::Cyan,
            border: Color::DarkGray,
            error: Color::Red,
            wrap: Wrap {
                blocks: true,
                focused_block: true,
                titles: false,
                pages_list: false,
            },
            keys: KeySet {
                undo: KeyBind::ctrl('z'),
                redo: KeyBind::ctrl('r'),
                copy: KeyBind::ctrl('c'),
                cut: KeyBind::ctrl('x'),
                paste: KeyBind::ctrl('y'),
                task: KeyBind::ctrl('t'),
                open_link: KeyBind::ctrl(']'),
                open_block: KeyBind::ctrl('b'),
                back: KeyBind::ctrl('o'),
            },
            tasks: true,
            left_click_asks: false,
            search: 'f',
        }
    }
}

/// A value to write into the config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Setting {
    Bool(bool),
    Number(u16),
    Text(String),
}

/// One changed setting: `[table]`, `key`, and its new value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub table: &'static str,
    pub key: &'static str,
    pub value: Setting,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    layout: Layout,
    #[serde(default)]
    theme: Theme,
    #[serde(default)]
    wrap: WrapFile,
    #[serde(default)]
    tasks: Tasks,
    #[serde(default)]
    mouse: Mouse,
    /// The names of [`KeySet::slots`], and `search`.
    #[serde(default)]
    keys: BTreeMap<String, String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Tasks {
    enabled: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Mouse {
    left_click_asks: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct WrapFile {
    blocks: Option<bool>,
    focused_block: Option<bool>,
    titles: Option<bool>,
    pages_list: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Layout {
    editor_width_percent: Option<u16>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Theme {
    accent: Option<String>,
    border: Option<String>,
    error: Option<String>,
}

impl Config {
    /// Parses config text. Any unknown key or bad value is an error: the
    /// caller then falls back to the defaults.
    ///
    /// # Errors
    /// A one-line description of the problem.
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|e| e.message().to_string())?;
        let mut config = Self::default();
        if let Some(percent) = file.layout.editor_width_percent {
            if !(20..=90).contains(&percent) {
                return Err("editor_width_percent must be between 20 and 90".into());
            }
            config.editor_width_percent = percent;
        }
        let color = |value: Option<String>, slot: &mut Color| -> Result<(), String> {
            if let Some(name) = value {
                *slot = name
                    .parse()
                    .map_err(|_| format!("unknown color \"{name}\""))?;
            }
            Ok(())
        };
        color(file.theme.accent, &mut config.accent)?;
        color(file.theme.border, &mut config.border)?;
        color(file.theme.error, &mut config.error)?;
        let wrap = &mut config.wrap;
        wrap.blocks = file.wrap.blocks.unwrap_or(wrap.blocks);
        wrap.focused_block = file.wrap.focused_block.unwrap_or(wrap.focused_block);
        wrap.titles = file.wrap.titles.unwrap_or(wrap.titles);
        wrap.pages_list = file.wrap.pages_list.unwrap_or(wrap.pages_list);
        config.tasks = file.tasks.enabled.unwrap_or(config.tasks);
        config.left_click_asks = file.mouse.left_click_asks.unwrap_or(false);
        for (name, key) in file.keys {
            if name == "search" {
                let mut letters = key.chars();
                config.search = match (letters.next(), letters.next()) {
                    (Some(letter), None) => search_key(letter)?,
                    _ => return Err("The search key must be one letter, a to z".into()),
                };
                continue;
            }
            let mut slots = config.keys.slots().into_iter();
            let Some((_, slot)) = slots.find(|(action, _)| *action == name) else {
                return Err(format!("unknown key \"{name}\" in [keys]"));
            };
            *slot = KeyBind::parse(&key)?;
        }
        config.keys = config.keys.checked()?;
        Ok(config)
    }

    /// The text of a config file with one setting changed. Everything else
    /// (comments, spacing, order, other settings) stays byte for byte.
    ///
    /// # Errors
    /// The text is not valid TOML, or not a config the app accepts.
    pub fn edit(text: &str, change: &Change) -> Result<String, String> {
        let broken = || "config.toml has a mistake. Fix it there first".to_string();
        let mut file: toml_edit::DocumentMut = text.parse().map_err(|_| broken())?;
        let new: toml_edit::Value = match &change.value {
            Setting::Bool(value) => (*value).into(),
            Setting::Number(value) => i64::from(*value).into(),
            Setting::Text(value) => value.as_str().into(),
        };
        if !file.contains_key(change.table) {
            // A new table goes at the end, after any comments that close the file.
            let mut table = toml_edit::Table::new();
            let closing = file.trailing().as_str().unwrap_or("").to_string();
            if !closing.is_empty() {
                table.decor_mut().set_prefix(format!("{closing}\n"));
                file.set_trailing("");
            }
            file.insert(change.table, toml_edit::Item::Table(table));
        }
        let table = file
            .get_mut(change.table)
            .and_then(toml_edit::Item::as_table_like_mut)
            .ok_or_else(broken)?;
        match table.get_mut(change.key).map(toml_edit::Item::as_value_mut) {
            // Keep what is written around the old value, e.g. a comment after it.
            Some(Some(old)) => {
                let around = old.decor().clone();
                *old = new;
                *old.decor_mut() = around;
            }
            Some(None) => return Err(broken()),
            None => {
                table.insert(change.key, toml_edit::value(new));
            }
        }
        // A file the app would refuse at the next start is left alone too:
        // the change would be lost there without a word.
        let text = file.to_string();
        Self::parse(&text).map_err(|problem| format!("config.toml has a mistake: {problem}"))?;
        Ok(text)
    }

    /// Changes one setting in the config file, creating the file if needed.
    ///
    /// # Errors
    /// The file can't be read as TOML, or can't be written.
    pub fn write(path: &Path, change: &Change) -> Result<(), String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(format!("Can't read config.toml: {error}")),
        };
        let text = Self::edit(&text, change)?;
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, text));
        written.map_err(|error| format!("Can't write config.toml: {error}"))
    }

    /// Where the config file lives: `$XDG_CONFIG_HOME/log-vault/config.toml`,
    /// or `~/.config/log-vault/config.toml`.
    #[must_use]
    pub fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join("log-vault").join("config.toml"))
    }

    /// The database file used when none is given on the command line:
    /// `$XDG_DATA_HOME/log-vault/log-vault.db`, or
    /// `~/.local/share/log-vault/log-vault.db`. Not in Downloads, Desktop or
    /// Documents, which macOS blocks for terminal apps.
    #[must_use]
    pub fn default_database() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_DATA_HOME")
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })?;
        Some(base.join("log-vault").join("log-vault.db"))
    }

    /// Creates the database folder (and missing parents) readable only by you.
    ///
    /// # Errors
    /// If the folder can't be created.
    pub fn create_private_folder(folder: &std::path::Path) -> std::io::Result<()> {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder)
    }

    /// Loads the config file. Missing file: defaults. A file that can't be
    /// read, or has a mistake: defaults plus a warning to show.
    #[must_use]
    pub fn load() -> (Self, Option<String>) {
        Self::path().map_or_else(|| (Self::default(), None), |path| Self::load_from(&path))
    }

    /// [`Config::load`] for the file at `path`.
    #[must_use]
    pub fn load_from(path: &Path) -> (Self, Option<String>) {
        let ignored = |problem: String| {
            let warning = format!("config.toml ignored: {problem}");
            (Self::default(), Some(warning))
        };
        match std::fs::read_to_string(path) {
            Ok(text) => match Self::parse(&text) {
                Ok(config) => (config, None),
                Err(problem) => ignored(problem),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(error) => ignored(error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A missing file is the defaults. A file that can't be used, also one
    /// that can't be read as text, is the defaults and a warning.
    #[test]
    fn a_file_that_cant_be_used_gives_a_warning() {
        let folder = std::env::temp_dir().join(format!("lv-config-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("config.toml");
        assert_eq!(Config::load_from(&file), (Config::default(), None));
        std::fs::write(&file, "[tasks]\nenabled = false\n").unwrap();
        let (config, warning) = Config::load_from(&file);
        assert!(!config.tasks && warning.is_none());
        for unusable in [&b"[layout]\neditor_width_percent = 5\n"[..], &[0xff, 0xfe]] {
            std::fs::write(&file, unusable).unwrap();
            let (config, warning) = Config::load_from(&file);
            assert_eq!(config, Config::default());
            let warning = warning.unwrap();
            assert!(warning.starts_with("config.toml ignored: "), "{warning}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn parses_or_rejects() {
        assert_eq!(Config::parse(""), Ok(Config::default()));
        let config =
            Config::parse("[layout]\neditor_width_percent = 50\n[theme]\naccent = \"#ff0000\"")
                .unwrap();
        assert_eq!(
            (config.editor_width_percent, config.accent),
            (50, Color::Rgb(255, 0, 0))
        );
        assert!(Config::parse("[layout]\neditor_width_percent = 5").is_err());
        assert!(Config::parse("[theme]\naccent = \"not a color\"").is_err());
        assert!(Config::parse("[theme]\nunknown = 1").is_err());

        let config = Config::parse("[wrap]\ntitles = true\n[keys]\nundo = \"alt-u\"").unwrap();
        assert!(config.wrap.titles && config.wrap.blocks);
        assert_eq!(
            (config.keys.undo.label(), config.keys.redo.label()),
            ("Alt-U".into(), "Ctrl-R".into())
        );
        let config = Config::parse("[keys]\nundo = \"cmd-z\"\nredo = \"Cmd-Shift-Z\"").unwrap();
        assert_eq!(
            (config.keys.undo, config.keys.redo),
            (KeyBind::CMD_UNDO, KeyBind::CMD_REDO)
        );
        assert_eq!(config.keys.redo.to_string(), "cmd-shift-z");
        let config = Config::parse("[tasks]\nenabled = false\n[keys]\ntask = \"alt-t\"").unwrap();
        assert_eq!(
            (config.tasks, config.keys.task.label()),
            (false, "Alt-T".into())
        );
        // A key that another action gave up is free, in any order.
        let config = Config::parse("[keys]\ncopy = \"ctrl-x\"\ncut = \"ctrl-c\"").unwrap();
        assert_eq!(
            (config.keys.copy.label(), config.keys.cut.label()),
            ("Ctrl-X".into(), "Ctrl-C".into())
        );
        assert_eq!(Config::parse("[keys]\nsearch = \"s\"").unwrap().search, 's');
        for bad in [
            "undo = \"ctrl-q\"",
            "undo = \"z\"",
            "undo = \"ctrl-zz\"",
            "undo = \"ctrl-shift-z\"",
            "undo = \"ctrl-r\"",
            "undo = \"ctrl-t\"",
            "task = \"ctrl-z\"",
            "task = \"ctrl-r\"",
            "undo = \"ctrl-c\"",
            "copy = \"ctrl-y\"",
            "cut = \"ctrl-b\"",
            "back = \"ctrl-]\"",
            "back = \"ctrl-5\"",
            "copi = \"alt-c\"",
            "search = \"g\"",
            "search = \"u\"",
            "search = \"h\"",
            "search = \"l\"",
            "search = \"ff\"",
            "search = \"F\"",
        ] {
            assert!(Config::parse(&format!("[keys]\n{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn changing_a_setting_keeps_the_rest_of_the_file() {
        let change = |table, key, value| Change { table, key, value };
        let wrap = change("wrap", "blocks", Setting::Bool(false));
        // However the setting is written, only its value changes.
        for (before, after) in [
            (
                "# mine\n[wrap]   # how text wraps\nblocks = true  # long lines\n\ntitles=false\n",
                "# mine\n[wrap]   # how text wraps\nblocks = false  # long lines\n\ntitles=false\n",
            ),
            (
                "wrap.blocks = true # dotted\n",
                "wrap.blocks = false # dotted\n",
            ),
            (
                "wrap = { titles = true, blocks = true } # inline\n",
                "wrap = { titles = true, blocks = false } # inline\n",
            ),
            // Not there yet: added under its table.
            (
                "[wrap]\ntitles = true\n",
                "[wrap]\ntitles = true\nblocks = false\n",
            ),
            (
                "# only a comment\n",
                "# only a comment\n\n[wrap]\nblocks = false\n",
            ),
            ("", "[wrap]\nblocks = false\n"),
        ] {
            assert_eq!(
                Config::edit(before, &wrap).as_deref(),
                Ok(after),
                "{before}"
            );
        }
        let text = Config::edit(
            "",
            &change("layout", "editor_width_percent", Setting::Number(50)),
        );
        let text = Config::edit(
            &text.unwrap(),
            &change("keys", "undo", Setting::Text("alt-u".into())),
        );
        let config = Config::parse(&text.unwrap()).unwrap();
        assert_eq!(
            (config.editor_width_percent, config.keys.undo.label()),
            (50, "Alt-U".into())
        );

        // A file with a mistake is written only if the change corrects it.
        assert!(Config::edit("[wrap\nblocks = true", &wrap).is_err());
        assert!(Config::edit("wrap = 3", &wrap).is_err());
        assert!(Config::edit("[theme]\nunknown = 1", &wrap).is_err());
        let narrow = "[layout]\neditor_width_percent = 5\n";
        assert!(Config::edit(narrow, &wrap).is_err());
        assert_eq!(
            Config::edit(
                narrow,
                &change("layout", "editor_width_percent", Setting::Number(50)),
            ),
            Ok("[layout]\neditor_width_percent = 50\n".into())
        );
    }

    #[cfg(unix)]
    #[test]
    fn database_folder_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("lv-folder-{}", std::process::id()));
        let folder = base.join("log-vault");
        Config::create_private_folder(&folder).unwrap();
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let modes = (mode(&base), mode(&folder));
        std::fs::remove_dir_all(&base).unwrap();
        assert_eq!(modes, (0o700, 0o700));
    }
}
