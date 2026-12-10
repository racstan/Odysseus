//! `settings.json`: schema, defaults, load and atomic save. The TypeScript mirror is
//! `app/ui/src/lib/settings.ts`; docs/ARCHITECTURE.md has the schema.
//!
//! Missing fields take defaults and unknown fields are kept (each struct carries an `extra`
//! map), so an older build never drops what a newer one wrote.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const FILE_NAME: &str = "settings.json";

const UPDATE_MODES: [&str; 3] = ["auto", "notify", "off"];
const ACTION_OUTPUTS: [&str; 3] = ["replace", "show", "agent"];

type Extra = Map<String, Value>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub actions: Vec<ActionSpec>,
    pub hotkeys: Hotkeys,
    pub leader_key: Option<String>,
    pub eyes: Eyes,
    pub appearance: Appearance,
    /// Which default look the file has been through (`LOOK_VERSION`). Missing (0) in files saved
    /// before the Greek look: `normalize` then moves a look the user never changed to it once.
    #[serde(default)]
    pub look_version: u32,
    pub updates: String,
    #[serde(deserialize_with = "lenient_bool")]
    pub launch_at_login: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionSpec {
    pub name: String,
    pub prompt: String,
    /// "replace" | "show" | "agent"
    pub output: String,
    #[serde(default)]
    pub use_thread_context: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Hotkeys {
    pub summon: String,
    /// Slots 1–5.
    pub actions: Vec<String>,
    pub ask_selection: String,
    pub screenshot: String,
    pub clear: String,
    pub cycle_thinking: String,
    /// "Bring Odysseus here". Missing from files saved before 0.1.6; the struct default fills it in.
    pub bring: String,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Face themes (SPEC §4); anything else reads as the default, "aegean".
pub const THEMES: [&str; 7] = [
    "midnight", "graphite", "snow", "ocean", "rose", "forest", "aegean",
];
/// The theme of new installs and of looks never changed: the Greek look's sea blue and bronze.
pub const DEFAULT_THEME: &str = "aegean";
/// The theme every look had before the Greek look.
const OLD_DEFAULT_THEME: &str = "midnight";
/// The default look the settings are on: 1 is the Greek look (the helmet, a short dark curly
/// beard, the Aegean theme) on the pill; 2 puts it on the cute human head. Files without it are older.
pub const LOOK_VERSION: u32 = 2;
/// Worn over the hair; anything else reads as "none". The pilos (a felt cap) is the head's only.
pub const HEADWEARS: [&str; 4] = ["none", "helmet", "laurel", "pilos"];
/// The avatar style: the cute human head, its eyes only, the head on a full body, or the
/// classic pill; anything else reads as the head.
pub const AVATARS: [&str; 4] = ["head", "eyes", "body", "pill"];
/// The full body's build; anything else reads as "average".
pub const BUILDS: [&str; 3] = ["average", "slim", "sturdy"];
/// The full body's outfit; anything else reads as the tunic and cape.
pub const OUTFITS: [&str; 3] = ["chiton", "traveller", "armour"];
/// The head's height in px; anything outside reads as `None` (follow the bar's size).
pub const HEAD_SIZE: std::ops::RangeInclusive<u16> = 64..=240;
/// The Greek look's parts.
pub const GREEK_HEADWEAR: &str = "helmet";
pub const GREEK_BEARD: &str = "curly";
pub const GREEK_BEARD_COLOUR: &str = "#4A3324";
/// Eye colour choices: the thinking level, a fixed colour, or `custom`; anything else reads as "level".
pub const EYE_COLOURS: [&str; 8] = [
    "level", "cyan", "lime", "amber", "pink", "violet", "white", "custom",
];
pub const DEFAULT_CUSTOM_COLOUR: &str = "#5EF6F0";
/// Appearance (SPEC §4): the styles of each part; anything else reads as the first, "none".
pub const LASHES: [&str; 3] = ["none", "feminine", "masculine"];
pub const BROWS: [&str; 5] = ["none", "soft", "natural", "thick", "arched"];
pub const HAIRS: [&str; 13] = [
    "none",
    "tuft",
    "bangs",
    "bun",
    "curly",
    "spiky",
    "swept",
    "sidebangs",
    "bob",
    "long",
    "waves",
    "ponytail",
    "pigtails",
];
pub const MUSTACHES: [&str; 5] = ["none", "classic", "handlebar", "pencil", "walrus"];
pub const BEARDS: [&str; 6] = ["none", "stubble", "goatee", "chinstrap", "full", "curly"];
/// The mouth and nose (docs/EYES.md). Unlike the other parts the mouth is on by default, so a
/// missing or unknown value reads as the default rather than "none".
pub const MOUTHS: [&str; 5] = ["none", "line", "cartoon", "cat", "dot"];
pub const NOSES: [&str; 4] = ["none", "button", "cat", "curve"];
pub const DEFAULT_MOUTH: &str = "line";
pub const DEFAULT_NOSE: &str = "none";
pub const DEFAULT_HAIR_COLOUR: &str = "#5B3B2C";
/// Seconds of nothing happening before the open bar folds (SPEC §3, auto-collapse), and the range.
pub const DEFAULT_COLLAPSE_SECONDS: u16 = 30;
pub const COLLAPSE_SECONDS: std::ops::RangeInclusive<u16> = 5..=1800;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Eyes {
    pub hidden: bool,
    /// "small" | "medium" | "large"; anything else reads as small.
    pub size: String,
    /// Pill positions (physical px, top-left) keyed by monitor-layout signature.
    pub positions: BTreeMap<String, Point>,
    /// One of `THEMES`; anything else reads as "midnight".
    pub theme: String,
    /// One of `EYE_COLOURS`; anything else reads as "level".
    pub eye_colour: String,
    /// `#RRGGBB`, used when `eye_colour` is "custom"; anything else reads as `#5EF6F0`.
    pub custom_colour: String,
    /// Fold the open bar back to the pill after `collapse_seconds` with nothing happening.
    pub auto_collapse: bool,
    /// 5-1800; anything else reads as the default, 30.
    #[serde(deserialize_with = "lenient_collapse_seconds")]
    pub collapse_seconds: u16,
    #[serde(flatten)]
    pub extra: Extra,
}

/// Settings > Appearance (SPEC §4): every part's style and colour. Colours are `#RRGGBB`;
/// `None` means the mustache and beard follow the hair colour, and the lashes and brows are
/// drawn in the automatic colour for the theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    /// One of `AVATARS`.
    pub avatar: String,
    /// One of `BUILDS`: the full body's build.
    pub body_build: String,
    /// One of `OUTFITS`: the full body's outfit.
    pub body_outfit: String,
    /// The head's height in px (`HEAD_SIZE`), or `None` to follow the bar's size.
    #[serde(deserialize_with = "lenient_head_size")]
    pub head_size: Option<u16>,
    /// The head's own parts, each on unless switched off.
    #[serde(deserialize_with = "lenient_bool_on")]
    pub head_hair: bool,
    #[serde(deserialize_with = "lenient_bool_on")]
    pub head_beard: bool,
    #[serde(deserialize_with = "lenient_bool_on")]
    pub head_mustache: bool,
    #[serde(deserialize_with = "lenient_bool_on")]
    pub head_brows: bool,
    #[serde(deserialize_with = "lenient_bool_on")]
    pub head_blush: bool,
    /// One of `HEADWEARS`.
    pub headwear: String,
    /// One of `HAIRS`.
    pub hair: String,
    pub hair_colour: String,
    /// One of `MUSTACHES`.
    pub mustache: String,
    pub mustache_colour: Option<String>,
    /// One of `BEARDS`.
    pub beard: String,
    pub beard_colour: Option<String>,
    /// One of `LASHES`.
    pub lashes: String,
    pub lash_colour: Option<String>,
    /// One of `BROWS`.
    pub brows: String,
    pub brow_colour: Option<String>,
    /// One of `MOUTHS`.
    pub mouth: String,
    /// One of `NOSES`.
    pub nose: String,
    /// A skin tone `#RRGGBB` for the face in the pill, or `None` for the theme's own face.
    pub skin: Option<String>,
    /// Greek touches, each on by default: the crest sways while Hermes works, the headwear
    /// glints when a task finishes, a Greek-key band under the Settings and History headers.
    #[serde(deserialize_with = "lenient_bool_on")]
    pub crest_sway: bool,
    #[serde(deserialize_with = "lenient_bool_on")]
    pub finish_glint: bool,
    #[serde(deserialize_with = "lenient_bool_on")]
    pub greek_key: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Default for Appearance {
    /// The Greek look on the head: the helmet and a short dark curly beard, every other part off.
    fn default() -> Self {
        Self {
            avatar: AVATARS[0].into(),
            beard: GREEK_BEARD.into(),
            beard_colour: Some(GREEK_BEARD_COLOUR.into()),
            headwear: GREEK_HEADWEAR.into(),
            ..Self::plain()
        }
    }
}

impl Appearance {
    /// Every part off but the mouth: the look before the Greek look.
    fn plain() -> Self {
        Self {
            avatar: "pill".into(),
            body_build: BUILDS[0].into(),
            body_outfit: OUTFITS[0].into(),
            head_size: None,
            head_hair: true,
            head_beard: true,
            head_mustache: true,
            head_brows: true,
            head_blush: true,
            headwear: HEADWEARS[0].into(),
            hair: HAIRS[0].into(),
            hair_colour: DEFAULT_HAIR_COLOUR.into(),
            mustache: MUSTACHES[0].into(),
            mustache_colour: None,
            beard: BEARDS[0].into(),
            beard_colour: None,
            lashes: LASHES[0].into(),
            lash_colour: None,
            brows: BROWS[0].into(),
            brow_colour: None,
            mouth: DEFAULT_MOUTH.into(),
            nose: DEFAULT_NOSE.into(),
            skin: None,
            crest_sway: true,
            finish_glint: true,
            greek_key: true,
            extra: Extra::new(),
        }
    }

    /// The same parts and colours as `other`, the headwear and the head's settings left out
    /// (older files have none).
    fn same_parts(&self, other: &Self) -> bool {
        let mut a = self.clone();
        a.headwear = other.headwear.clone();
        a.avatar = other.avatar.clone();
        a.body_build = other.body_build.clone();
        a.body_outfit = other.body_outfit.clone();
        a.head_size = other.head_size;
        a.head_hair = other.head_hair;
        a.head_beard = other.head_beard;
        a.head_mustache = other.head_mustache;
        a.head_brows = other.head_brows;
        a.head_blush = other.head_blush;
        a.extra = other.extra.clone();
        a == *other
    }

    /// Unknown styles read as "none" (the mouth and nose: as their default), a bad hair colour as the default and a bad part colour as
    /// `None`; colours are upper-cased.
    pub fn normalize(&mut self) {
        fn style(v: &mut String, known: &[&str]) {
            if !known.contains(&v.as_str()) {
                *v = known[0].into();
            }
        }
        fn colour(v: &mut Option<String>) {
            *v = v
                .take()
                .filter(|c| is_hex_colour(c))
                .map(|c| c.to_uppercase());
        }
        style(&mut self.avatar, &AVATARS);
        style(&mut self.body_build, &BUILDS);
        style(&mut self.body_outfit, &OUTFITS);
        self.head_size = self.head_size.filter(|h| HEAD_SIZE.contains(h));
        style(&mut self.headwear, &HEADWEARS);
        style(&mut self.hair, &HAIRS);
        style(&mut self.mustache, &MUSTACHES);
        style(&mut self.beard, &BEARDS);
        style(&mut self.lashes, &LASHES);
        style(&mut self.brows, &BROWS);
        if !MOUTHS.contains(&self.mouth.as_str()) {
            self.mouth = DEFAULT_MOUTH.into();
        }
        if !NOSES.contains(&self.nose.as_str()) {
            self.nose = DEFAULT_NOSE.into();
        }
        self.hair_colour = if is_hex_colour(&self.hair_colour) {
            self.hair_colour.to_uppercase()
        } else {
            DEFAULT_HAIR_COLOUR.into()
        };
        colour(&mut self.mustache_colour);
        colour(&mut self.beard_colour);
        colour(&mut self.lash_colour);
        colour(&mut self.brow_colour);
        colour(&mut self.skin);
    }
}

/// True for `#` and six hex digits.
fn is_hex_colour(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A boolean as written by hand: `true`/`false`, or the strings "true", "false", "yes", "no"
/// (any case). Anything else reads as false.
fn lenient_bool<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Bool(b) => b,
        Value::String(s) => matches!(s.trim().to_lowercase().as_str(), "true" | "yes"),
        _ => false,
    })
}

/// A switch that is on unless it says off: `false`, or "false"/"no" (any case).
fn lenient_bool_on<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Bool(b) => b,
        Value::String(s) => !matches!(s.trim().to_lowercase().as_str(), "false" | "no"),
        _ => true,
    })
}

/// `collapseSeconds` as written by hand: a value that is negative, fractional, too big for a
/// `u16` or not a number reads as the default, instead of failing the whole file (which `load`
/// would then set aside as `.bad`).
fn lenient_collapse_seconds<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    Ok(Value::deserialize(d)?
        .as_u64()
        .and_then(|s| u16::try_from(s).ok())
        .filter(|s| COLLAPSE_SECONDS.contains(s))
        .unwrap_or(DEFAULT_COLLAPSE_SECONDS))
}

impl Eyes {
    /// Values the app knows; anything else reads as the default.
    pub fn normalize(&mut self) {
        if !COLLAPSE_SECONDS.contains(&self.collapse_seconds) {
            self.collapse_seconds = DEFAULT_COLLAPSE_SECONDS;
        }
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = DEFAULT_THEME.into();
        }
        if !EYE_COLOURS.contains(&self.eye_colour.as_str()) {
            self.eye_colour = EYE_COLOURS[0].into();
        }
        if is_hex_colour(&self.custom_colour) {
            self.custom_colour = self.custom_colour.to_uppercase();
        } else {
            self.custom_colour = DEFAULT_CUSTOM_COLOUR.into();
        }
    }
}

impl Default for Eyes {
    fn default() -> Self {
        Self {
            hidden: false,
            size: "small".into(),
            positions: BTreeMap::new(),
            theme: DEFAULT_THEME.into(),
            eye_colour: EYE_COLOURS[0].into(),
            custom_colour: DEFAULT_CUSTOM_COLOUR.into(),
            auto_collapse: true,
            collapse_seconds: DEFAULT_COLLAPSE_SECONDS,
            extra: Extra::new(),
        }
    }
}

/// Install updates automatically, except on macOS: there the app is signed ad hoc, so each
/// update loses the permissions granted to the last build (docs/adr/0005-macos-unsigned-build.md),
/// and the user should choose when that happens.
pub const DEFAULT_UPDATES: &str = if cfg!(target_os = "macos") {
    "notify"
} else {
    "auto"
};

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            actions: default_actions(),
            hotkeys: Hotkeys::default(),
            // Winku uses plain Ctrl+Alt; Odysseus adds Shift so both can run side by side.
            leader_key: Some(DEFAULT_LEADER.into()),
            eyes: Eyes::default(),
            appearance: Appearance::default(),
            look_version: LOOK_VERSION,
            updates: DEFAULT_UPDATES.into(),
            launch_at_login: true,
            extra: Extra::new(),
        }
    }
}

/// The default leader key: replaces `Ctrl+Alt` in every binding.
pub const DEFAULT_LEADER: &str = "Ctrl+Alt+Shift";

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            summon: "Ctrl+Alt+Space".into(),
            actions: (1..=5).map(|n| format!("Ctrl+Alt+{n}")).collect(),
            ask_selection: "Ctrl+Alt+Q".into(),
            screenshot: "Ctrl+Alt+S".into(),
            clear: "Ctrl+Alt+X".into(),
            cycle_thinking: "Ctrl+Alt+T".into(),
            bring: "Ctrl+Alt+B".into(),
            extra: Extra::new(),
        }
    }
}

pub fn default_actions() -> Vec<ActionSpec> {
    let action = |name: &str, prompt: &str, output: &str, thread: bool| ActionSpec {
        name: name.into(),
        prompt: prompt.into(),
        output: output.into(),
        use_thread_context: thread,
        extra: Extra::new(),
    };
    vec![
        action(
            "Rewrite",
            "Rewrite the selected text so it reads clearly and naturally. Keep the meaning, language and \
             roughly the same length. Reply with the rewritten text only.",
            "replace",
            false,
        ),
        action(
            "Fix grammar",
            "Fix spelling, grammar and punctuation in the selected text. Change nothing else. Reply with \
             the corrected text only.",
            "replace",
            false,
        ),
        action(
            "Shorter",
            "Make the selected text noticeably shorter without losing anything important. Keep the tone. \
             Reply with the shortened text only.",
            "replace",
            false,
        ),
        action(
            "Explain",
            "Explain the selected text in plain words. Be brief; use a short list only if it helps.",
            "show",
            false,
        ),
        action(
            "Do it",
            "The selected text is a task or instruction. Carry it out with your tools, then say briefly \
             what you did.",
            "agent",
            true,
        ),
    ]
}

impl Settings {
    /// Fills in what a hand-edited or older file may lack: exactly five action slots and five
    /// action hotkeys.
    pub fn normalize(&mut self) {
        self.eyes.normalize();
        self.appearance.normalize();
        self.adopt_greek_look();
        if !UPDATE_MODES.contains(&self.updates.as_str()) {
            self.updates = DEFAULT_UPDATES.into();
        }
        let defaults = default_actions();
        for action in &mut self.actions {
            if !ACTION_OUTPUTS.contains(&action.output.as_str()) {
                action.output = "replace".into();
            }
        }
        self.actions.truncate(5);
        let have = self.actions.len();
        self.actions.extend(defaults.into_iter().skip(have));
        self.hotkeys.actions.truncate(5);
        let have = self.hotkeys.actions.len();
        self.hotkeys
            .actions
            .extend(Hotkeys::default().actions.into_iter().skip(have));
        // The "guide follows the selection" setting of v0.1.5 is gone.
        self.extra.remove("guideFollowsSelection");
        self.version = 1;
    }
}

/// Backend settings that earlier builds (Winku, Achilles) kept in `settings.json`. Hermes keeps
/// them now, so they are moved once (`hermes::migrate_legacy`) and then dropped from the file.
pub const LEGACY_BACKEND_KEYS: [&str; 12] = [
    "provider",
    "main",
    "quick",
    "contextLimit",
    "compactionReserveTokens",
    "askBeforeRunning",
    "alwaysAllow",
    "assistantStyle",
    "voiceProfiles",
    "voice",
    "memory",
    "search",
];

/// What from the leftover backend keys has a Hermes setting of the same meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegacyBackend {
    /// Both memory recall and tidying were off: Hermes's memory goes off.
    pub memory_off: bool,
    /// "Ask before running" was on: Hermes asks every time. When it was off nothing is
    /// carried over: Hermes keeps its own default.
    pub manual_approvals: bool,
}

/// The settings to carry over, or none when the file holds no leftover backend key. The model,
/// provider, keys, voice and search are not carried over: Hermes has its own.
pub fn legacy_backend(extra: &Extra) -> Option<LegacyBackend> {
    if !LEGACY_BACKEND_KEYS.iter().any(|k| extra.contains_key(*k)) {
        return None;
    }
    let memory = extra.get("memory");
    let off = |key: &str| memory.and_then(|m| m.get(key)).and_then(Value::as_bool) == Some(false);
    Some(LegacyBackend {
        memory_off: off("recall") && off("tidy"),
        manual_approvals: extra.get("askBeforeRunning").and_then(Value::as_bool) == Some(true),
    })
}

/// Removes every leftover backend key.
pub fn strip_legacy(extra: &mut Extra) {
    for key in LEGACY_BACKEND_KEYS {
        extra.remove(key);
    }
}

pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}

/// Loads settings. A missing file gives defaults. A file that isn't valid JSON is moved aside
/// to `settings.json.bad` so the user's edits aren't silently overwritten, then defaults are used.
pub fn load(data_dir: &Path) -> Settings {
    let file = path(data_dir);
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(_) => return Settings::default(),
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(mut settings) => {
            settings.normalize();
            settings
        }
        Err(e) => {
            eprintln!(
                "odysseus: {} is invalid ({e}); using defaults",
                file.display()
            );
            let _ = fs::rename(&file, data_dir.join(format!("{FILE_NAME}.bad")));
            Settings::default()
        }
    }
}

/// Writes to a temporary file in the same folder and renames it over the old one, so a crash
/// mid-write never leaves a truncated settings file.
pub fn save(data_dir: &Path, settings: &Settings) -> std::io::Result<()> {
    fs::create_dir_all(data_dir)?;
    let tmp = data_dir.join(format!("{FILE_NAME}.tmp"));
    {
        let mut file = fs::File::create(&tmp)?;
        let text = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)?;
        file.write_all(text.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path(data_dir))
}

/// The head's height as written by hand: a whole number in `HEAD_SIZE`, anything else `None`.
fn lenient_head_size<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u16>, D::Error> {
    Ok(Value::deserialize(d)?
        .as_u64()
        .and_then(|n| u16::try_from(n).ok())
        .filter(|n| HEAD_SIZE.contains(n)))
}

/// True when a change affects hotkey registration.
pub fn hotkeys_changed(old: &Settings, new: &Settings) -> bool {
    old.hotkeys != new.hotkeys || old.leader_key != new.leader_key
}

impl Settings {
    /// Once, for a file from before the Greek look: a look the user never changed (the old
    /// theme and every part as it started) takes the Greek look on the head; any other look is
    /// kept as it is, on the pill, with no headwear. A file from the pill's Greek look (version 1)
    /// moves to the head only if that look was never changed. Then the file is marked as through
    /// it, so this never runs again.
    fn adopt_greek_look(&mut self) {
        if self.look_version >= LOOK_VERSION {
            return;
        }
        if self.look_version == 1 {
            let untouched = self.eyes.theme == DEFAULT_THEME
                && self.appearance.same_parts(&Appearance::default())
                && self.appearance.headwear == GREEK_HEADWEAR;
            self.appearance.avatar = if untouched { AVATARS[0] } else { "pill" }.into();
            self.look_version = LOOK_VERSION;
            return;
        }
        // A file with no eyes or appearance section reads them as today's defaults: untouched too.
        let theme = self.eyes.theme.as_str();
        let untouched = (theme == OLD_DEFAULT_THEME || theme == DEFAULT_THEME)
            && (self.appearance.same_parts(&Appearance::plain())
                || self.appearance.same_parts(&Appearance::default()));
        if untouched {
            self.eyes.theme = DEFAULT_THEME.into();
            let extra = std::mem::take(&mut self.appearance.extra);
            self.appearance = Appearance {
                extra,
                ..Appearance::default()
            };
        } else {
            self.appearance.headwear = HEADWEARS[0].into();
            self.appearance.avatar = "pill".into();
        }
        self.look_version = LOOK_VERSION;
    }
}

/// Scopes `reset` accepts: the Settings pages, and `all`.
#[cfg(test)]
pub const RESET_SCOPES: [&str; 5] = ["actions", "keys", "appearance", "app", "all"];

/// `current` with one Settings page (or everything) back at its defaults. `appearance` keeps the
/// pill positions; unknown (`extra`) fields are kept everywhere. `all` also resets positions.
pub fn reset(current: &Settings, scope: &str) -> Result<Settings, String> {
    let d = Settings::default();
    let mut s = current.clone();
    // Defaults for a nested struct, keeping the unknown fields the current one carries.
    macro_rules! fresh {
        ($field:ident . $sub:ident) => {{
            let extra = std::mem::take(&mut s.$field.$sub);
            s.$field = d.$field.clone();
            s.$field.$sub = extra;
        }};
    }
    match scope {
        "actions" => s.actions = d.actions,
        "keys" => {
            fresh!(hotkeys.extra);
            s.leader_key = d.leader_key;
        }
        "appearance" => {
            // Every eye setting and every part; the pill's position has its own reset.
            let positions = std::mem::take(&mut s.eyes.positions);
            fresh!(eyes.extra);
            s.eyes.positions = positions;
            fresh!(appearance.extra);
        }
        "app" => {
            s.launch_at_login = d.launch_at_login;
            s.updates = d.updates;
        }
        "all" => {
            let mut next = d;
            next.extra = std::mem::take(&mut s.extra);
            next.version = s.version;
            fresh_extras(&mut next, &s);
            return Ok(next);
        }
        other => return Err(format!("unknown settings scope: {other}")),
    }
    Ok(s)
}

/// Carries the unknown fields of each nested struct from `from` into `to`.
fn fresh_extras(to: &mut Settings, from: &Settings) {
    to.hotkeys.extra = from.hotkeys.extra.clone();
    to.eyes.extra = from.eyes.extra.clone();
    to.appearance.extra = from.appearance.extra.clone();
}

/// The loaded settings and where they live. Managed Tauri state.
pub struct Store {
    pub data_dir: PathBuf,
    current: std::sync::Mutex<Settings>,
}

impl Store {
    pub fn open(data_dir: PathBuf) -> Self {
        let current = load(&data_dir);
        Self {
            data_dir,
            current: std::sync::Mutex::new(current),
        }
    }

    pub fn get(&self) -> Settings {
        self.current
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Normalizes, saves and swaps in `new`. Returns (old, new).
    pub fn replace(&self, mut new: Settings) -> Result<(Settings, Settings), String> {
        new.normalize();
        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        save(&self.data_dir, &new).map_err(|e| format!("could not save settings: {e}"))?;
        let old = std::mem::replace(&mut *current, new.clone());
        Ok((old, new))
    }

    /// Applies `change` to a copy of the current settings and saves it.
    pub fn update(
        &self,
        change: impl FnOnce(&mut Settings),
    ) -> Result<(Settings, Settings), String> {
        let mut next = self.get();
        change(&mut next);
        self.replace(next)
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use serde_json::json;

    #[test]
    fn leftover_backend_keys_are_read_then_dropped() {
        let mut s = Settings::default();
        assert_eq!(legacy_backend(&s.extra), None);
        s.extra.insert("future".into(), json!("kept"));
        assert_eq!(legacy_backend(&s.extra), None);

        s.extra
            .insert("provider".into(), json!({ "kind": "x", "key": "secret" }));
        assert_eq!(
            legacy_backend(&s.extra),
            Some(LegacyBackend {
                memory_off: false,
                manual_approvals: false
            })
        );
        s.extra
            .insert("memory".into(), json!({ "recall": false, "tidy": false }));
        s.extra.insert("askBeforeRunning".into(), json!(true));
        assert_eq!(
            legacy_backend(&s.extra),
            Some(LegacyBackend {
                memory_off: true,
                manual_approvals: true
            })
        );
        // Only one of the two switched off: Hermes's memory stays on. "Don't ask" carries nothing.
        s.extra
            .insert("memory".into(), json!({ "recall": false, "tidy": true }));
        s.extra.insert("askBeforeRunning".into(), json!(false));
        assert_eq!(
            legacy_backend(&s.extra),
            Some(LegacyBackend {
                memory_off: false,
                manual_approvals: false
            })
        );

        for key in LEGACY_BACKEND_KEYS {
            s.extra.insert(key.into(), json!(1));
        }
        strip_legacy(&mut s.extra);
        assert_eq!(s.extra.keys().collect::<Vec<_>>(), vec!["future"]);
        assert_eq!(legacy_backend(&s.extra), None);
    }

    /// Settings > Actions offers "Reset to default" using the UI's copy of the defaults
    /// (`app/ui/src/lib/defaults.ts`). Keep the two in step.
    #[test]
    fn ui_default_actions_match() {
        let ui = include_str!("../../ui/src/lib/defaults.ts");
        for action in default_actions() {
            for text in [&action.name, &action.prompt, &action.output] {
                assert!(
                    ui.contains(&format!("\"{text}\"")),
                    "defaults.ts is missing {text:?}"
                );
            }
        }
    }

    use super::*;

    #[test]
    fn defaults_match_the_schema() {
        let value = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["hotkeys"]["summon"], "Ctrl+Alt+Space");
        assert_eq!(value["hotkeys"]["cycleThinking"], "Ctrl+Alt+T");
        assert_eq!(value["hotkeys"]["actions"][4], "Ctrl+Alt+5");
        assert_eq!(value["leaderKey"], "Ctrl+Alt+Shift");
        assert_eq!(
            value["eyes"],
            json!({
                "hidden": false, "size": "small", "positions": {},
                "theme": "aegean", "eyeColour": "level", "customColour": "#5EF6F0",
                "autoCollapse": true, "collapseSeconds": 30
            })
        );
        assert_eq!(
            value["appearance"],
            json!({
                "avatar": "head", "bodyBuild": "average", "bodyOutfit": "chiton", "headSize": null,
                "headHair": true, "headBeard": true, "headMustache": true, "headBrows": true, "headBlush": true,
                "headwear": "helmet",
                "hair": "none", "hairColour": "#5B3B2C",
                "mustache": "none", "mustacheColour": null,
                "beard": "curly", "beardColour": "#4A3324",
                "lashes": "none", "lashColour": null,
                "brows": "none", "browColour": null,
                "mouth": "line", "nose": "none", "skin": null,
                "crestSway": true, "finishGlint": true, "greekKey": true
            })
        );
        assert_eq!(value["updates"], DEFAULT_UPDATES);
        assert_eq!(value["launchAtLogin"], true);
        let names: Vec<_> = value["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["name"].clone())
            .collect();
        assert_eq!(
            names,
            ["Rewrite", "Fix grammar", "Shorter", "Explain", "Do it"]
        );
        assert_eq!(value["actions"][4]["output"], "agent");
        assert_eq!(value["actions"][4]["useThreadContext"], true);
    }

    #[test]
    fn missing_fields_take_defaults() {
        let mut settings: Settings = serde_json::from_str(r#"{"launchAtLogin": false}"#).unwrap();
        settings.normalize();
        assert!(!settings.launch_at_login);
        assert_eq!(settings.actions.len(), 5);
        assert_eq!(settings.hotkeys, Hotkeys::default());
    }

    #[test]
    fn hotkeys_from_before_bring_get_its_default() {
        let old = json!({
            "hotkeys": {
                "summon": "F13",
                "actions": ["Ctrl+Alt+1", "Ctrl+Alt+2", "Ctrl+Alt+3", "Ctrl+Alt+4", "Ctrl+Alt+5"],
                "askSelection": "Ctrl+Alt+Q",
                "screenshot": "Ctrl+Alt+S",
                "clear": "Ctrl+Alt+X",
                "cycleThinking": "Ctrl+Alt+T"
            }
        });
        let settings: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(settings.hotkeys.summon, "F13");
        assert_eq!(settings.hotkeys.bring, "Ctrl+Alt+B");
    }

    #[test]
    fn the_removed_guide_setting_loads_and_is_dropped() {
        let mut settings: Settings =
            serde_json::from_str(r#"{"guideFollowsSelection": true, "leaderKey": "F13"}"#).unwrap();
        settings.normalize();
        assert_eq!(settings.leader_key.as_deref(), Some("F13"));
        let back = serde_json::to_value(&settings).unwrap();
        assert!(back.get("guideFollowsSelection").is_none());
    }

    /// A whole settings file as an older build wrote it, with every part as the user left it.
    fn old_file(theme: &str, hair: &str, beard: &str) -> Settings {
        let mut s: Settings = serde_json::from_value(json!({
            "version": 1,
            "eyes": { "theme": theme, "size": "medium", "eyeColour": "amber" },
            "appearance": {
                "hair": hair, "hairColour": "#5B3B2C", "mustache": "none", "mustacheColour": null,
                "beard": beard, "beardColour": null, "lashes": "none", "lashColour": null,
                "brows": "none", "browColour": null, "mouth": "line", "nose": "none", "skin": null,
                "sparkle": true
            }
        }))
        .unwrap();
        s.normalize();
        s
    }

    #[test]
    fn a_look_never_changed_takes_the_greek_look_once() {
        let s = old_file("midnight", "none", "none");
        assert_eq!(s.eyes.theme, "aegean");
        assert_eq!(s.appearance.headwear, "helmet");
        assert_eq!(s.appearance.beard, "curly");
        assert_eq!(
            s.appearance.beard_colour.as_deref(),
            Some(GREEK_BEARD_COLOUR)
        );
        assert_eq!(s.look_version, LOOK_VERSION);
        // What isn't the look stays, and so do unknown fields.
        assert_eq!(
            (s.eyes.size.as_str(), s.eyes.eye_colour.as_str()),
            ("medium", "amber")
        );
        assert_eq!(s.appearance.extra.get("sparkle"), Some(&json!(true)));
        // Through it once: going back to the old look afterwards is kept.
        let mut back = s.clone();
        back.eyes.theme = "midnight".into();
        back.appearance = Appearance::plain();
        let text = serde_json::to_string(&back).unwrap();
        let mut again: Settings = serde_json::from_str(&text).unwrap();
        again.normalize();
        assert_eq!(again.eyes.theme, "midnight");
        assert_eq!(again.appearance.headwear, "none");
        assert_eq!(again.appearance.beard, "none");
    }

    #[test]
    fn each_greek_touch_has_its_own_switch_on_by_default() {
        let d = Appearance::default();
        assert!(d.crest_sway && d.finish_glint && d.greek_key);
        let s: Settings = serde_json::from_value(json!({ "appearance": {
            "crestSway": false, "finishGlint": "no", "greekKey": 3
        } }))
        .unwrap();
        assert!(!s.appearance.crest_sway);
        assert!(!s.appearance.finish_glint);
        assert!(s.appearance.greek_key);
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["appearance"]["crestSway"], json!(false));
    }

    /// A file saved on the pill's Greek look (version 1).
    fn v1_file(theme: &str, appearance: Value) -> Settings {
        let mut s: Settings = serde_json::from_value(json!({
            "version": 1, "lookVersion": 1,
            "eyes": { "theme": theme, "size": "medium" },
            "appearance": appearance
        }))
        .unwrap();
        s.normalize();
        s
    }

    #[test]
    fn the_pills_greek_look_moves_to_the_head_only_if_never_changed() {
        let greek = json!({ "headwear": "helmet", "beard": "curly", "beardColour": "#4A3324", "sparkle": 1 });
        let s = v1_file("aegean", greek.clone());
        assert_eq!(s.appearance.avatar, "head");
        assert_eq!(s.appearance.headwear, "helmet");
        assert_eq!(s.appearance.extra.get("sparkle"), Some(&json!(1)));
        assert_eq!(s.look_version, LOOK_VERSION);
        // Any change keeps the pill: another theme, headwear, part or colour.
        let mut laurel = greek.clone();
        laurel["headwear"] = json!("laurel");
        let mut tuft = greek.clone();
        tuft["hair"] = json!("tuft");
        let mut ginger = greek.clone();
        ginger["beardColour"] = json!("#C0622D");
        for (theme, a) in [
            ("ocean", greek.clone()),
            ("aegean", laurel),
            ("aegean", tuft),
            ("aegean", ginger),
        ] {
            let s = v1_file(theme, a.clone());
            assert_eq!(s.appearance.avatar, "pill", "{theme} {a}");
            assert_eq!(s.look_version, LOOK_VERSION);
        }
        // Through it once: choosing the pill afterwards is kept.
        let mut back = v1_file("aegean", greek);
        back.appearance.avatar = "pill".into();
        let mut again: Settings =
            serde_json::from_str(&serde_json::to_string(&back).unwrap()).unwrap();
        again.normalize();
        assert_eq!(again.appearance.avatar, "pill");
    }

    #[test]
    fn the_head_size_and_avatar_read_leniently() {
        for (avatar, size, want_avatar, want_size) in [
            (json!("pill"), json!(120), "pill", Some(120)),
            (json!("robot"), json!(63), "head", None),
            (json!("Pill"), json!(241), "head", None),
            (json!("head"), json!("big"), "head", None),
            (json!("head"), json!(240), "head", Some(240)),
        ] {
            let mut s: Settings = serde_json::from_value(json!({
                "lookVersion": LOOK_VERSION,
                "appearance": { "avatar": avatar, "headSize": size, "headBeard": "no", "headBrows": 0 }
            }))
            .unwrap();
            s.normalize();
            assert_eq!(s.appearance.avatar, want_avatar);
            assert_eq!(s.appearance.head_size, want_size);
        }
        let s: Settings =
            serde_json::from_value(json!({ "appearance": { "headBeard": "no", "headBrows": 0 } }))
                .unwrap();
        assert!(!s.appearance.head_beard && s.appearance.head_brows && s.appearance.head_hair);
    }

    #[test]
    fn the_avatar_style_build_and_outfit_read_leniently() {
        for (avatar, build, outfit, want) in [
            (
                json!("eyes"),
                json!("slim"),
                json!("armour"),
                ("eyes", "slim", "armour"),
            ),
            (
                json!("body"),
                json!("sturdy"),
                json!("traveller"),
                ("body", "sturdy", "traveller"),
            ),
            (
                json!("body"),
                json!("huge"),
                json!("toga"),
                ("body", "average", "chiton"),
            ),
            (
                json!("Body"),
                json!("Slim"),
                json!("cape"),
                ("head", "average", "chiton"),
            ),
        ] {
            let mut s: Settings = serde_json::from_value(json!({
                "lookVersion": LOOK_VERSION,
                "appearance": { "avatar": avatar, "bodyBuild": build, "bodyOutfit": outfit }
            }))
            .unwrap();
            s.normalize();
            let a = &s.appearance;
            assert_eq!(
                (
                    a.avatar.as_str(),
                    a.body_build.as_str(),
                    a.body_outfit.as_str()
                ),
                want
            );
        }
        // A file from before the full body reads it as average, in the tunic and cape.
        let mut s: Settings = serde_json::from_value(
            json!({ "lookVersion": LOOK_VERSION, "appearance": { "avatar": "head" } }),
        )
        .unwrap();
        s.normalize();
        assert_eq!(
            (
                s.appearance.body_build.as_str(),
                s.appearance.body_outfit.as_str()
            ),
            ("average", "chiton")
        );
    }

    #[test]
    fn a_saved_look_is_kept_with_no_headwear() {
        for (theme, hair, beard) in [
            ("ocean", "none", "none"),
            ("midnight", "tuft", "none"),
            ("midnight", "none", "full"),
        ] {
            let s = old_file(theme, hair, beard);
            assert_eq!(s.eyes.theme, theme);
            assert_eq!(s.appearance.hair, hair);
            assert_eq!(s.appearance.beard, beard);
            assert_eq!(s.appearance.beard_colour, None);
            assert_eq!(s.appearance.headwear, "none", "{theme} {hair} {beard}");
            assert_eq!(s.appearance.avatar, "pill", "{theme} {hair} {beard}");
            assert_eq!(s.look_version, LOOK_VERSION);
        }
        // A new install starts on the Greek look and is marked as through it.
        let fresh = Settings::default();
        assert_eq!(
            (fresh.eyes.theme.as_str(), fresh.look_version),
            ("aegean", LOOK_VERSION)
        );
        assert_eq!(
            serde_json::to_value(&fresh).unwrap()["lookVersion"],
            json!(LOOK_VERSION)
        );
    }

    #[test]
    fn theme_and_eye_colour_bad_values_read_as_the_default() {
        for t in THEMES {
            let mut s: Settings = serde_json::from_value(
                json!({ "eyes": { "theme": t }, "lookVersion": LOOK_VERSION }),
            )
            .unwrap();
            s.normalize();
            assert_eq!(s.eyes.theme, t);
        }
        for c in EYE_COLOURS {
            let mut s: Settings =
                serde_json::from_value(json!({ "eyes": { "eyeColour": c } })).unwrap();
            s.normalize();
            assert_eq!(s.eyes.eye_colour, c);
        }
        let mut s: Settings = serde_json::from_value(
            json!({ "eyes": { "theme": "neon", "eyeColour": "teal", "customColour": "red" } }),
        )
        .unwrap();
        s.normalize();
        assert_eq!(s.eyes.theme, "aegean");
        assert_eq!(s.eyes.eye_colour, "level");
        assert_eq!(s.eyes.custom_colour, "#5EF6F0");
        // Old files have none of the three: today's defaults.
        let old: Settings = serde_json::from_value(json!({ "eyes": { "size": "small" } })).unwrap();
        assert_eq!(old.eyes.theme, "aegean");
        assert_eq!(old.eyes.eye_colour, "level");
    }

    #[test]
    fn appearance_is_the_greek_look_by_default_and_bad_values_read_as_defaults() {
        let d = Settings::default().appearance;
        assert_eq!(d, Appearance::default());
        assert_eq!(
            (
                d.headwear.as_str(),
                d.hair.as_str(),
                d.mustache.as_str(),
                d.beard.as_str()
            ),
            ("helmet", "none", "none", "curly")
        );
        assert_eq!(d.beard_colour.as_deref(), Some(GREEK_BEARD_COLOUR));
        assert_eq!((d.lashes.as_str(), d.brows.as_str()), ("none", "none"));
        assert_eq!(d.hair_colour, DEFAULT_HAIR_COLOUR);
        assert_eq!(d.mustache_colour, None);
        for (key, known) in [
            ("headwear", &HEADWEARS[..]),
            ("hair", &HAIRS[..]),
            ("mustache", &MUSTACHES[..]),
            ("beard", &BEARDS[..]),
            ("lashes", &LASHES[..]),
            ("brows", &BROWS[..]),
        ] {
            for v in known {
                let mut s: Settings = serde_json::from_value(
                    json!({ "appearance": { key: v }, "lookVersion": LOOK_VERSION }),
                )
                .unwrap();
                s.normalize();
                let back = serde_json::to_value(&s).unwrap();
                assert_eq!(back["appearance"][key], json!(v), "{key}");
            }
        }
        let mut s: Settings = serde_json::from_value(json!({ "appearance": {
            "hair": "mullet", "mustache": "fu", "beard": "pirate", "lashes": "glam", "brows": "bushy",
            "hairColour": "brown", "mustacheColour": "#abcdef", "beardColour": "#12",
            "browColour": "#00ff00"
        } }))
        .unwrap();
        s.normalize();
        let a = &s.appearance;
        assert_eq!(
            [&a.hair, &a.mustache, &a.beard, &a.lashes, &a.brows],
            ["none"; 5]
        );
        assert_eq!(a.hair_colour, DEFAULT_HAIR_COLOUR);
        assert_eq!(a.mustache_colour.as_deref(), Some("#ABCDEF"));
        assert_eq!(a.beard_colour, None);
        assert_eq!(a.lash_colour, None);
        assert_eq!(a.brow_colour.as_deref(), Some("#00FF00"));
    }

    #[test]
    fn mouth_is_on_by_default_and_unknown_mouths_and_noses_read_as_the_default() {
        let d = Appearance::default();
        assert_eq!(
            (d.mouth.as_str(), d.nose.as_str()),
            (DEFAULT_MOUTH, DEFAULT_NOSE)
        );
        assert_eq!(DEFAULT_MOUTH, "line");
        // An old file without them gets the default mouth.
        let old: Settings =
            serde_json::from_value(json!({ "appearance": { "hair": "bun" } })).unwrap();
        assert_eq!(
            (old.appearance.mouth.as_str(), old.appearance.nose.as_str()),
            (DEFAULT_MOUTH, DEFAULT_NOSE)
        );
        for (key, known) in [("mouth", &MOUTHS[..]), ("nose", &NOSES[..])] {
            for v in known {
                let mut s: Settings = serde_json::from_value(
                    json!({ "appearance": { key: v }, "lookVersion": LOOK_VERSION }),
                )
                .unwrap();
                s.normalize();
                assert_eq!(
                    serde_json::to_value(&s).unwrap()["appearance"][key],
                    json!(v),
                    "{key}"
                );
            }
        }
        let mut s: Settings =
            serde_json::from_value(json!({ "appearance": { "mouth": "grin", "nose": "snoot" } }))
                .unwrap();
        s.normalize();
        assert_eq!(
            (s.appearance.mouth.as_str(), s.appearance.nose.as_str()),
            (DEFAULT_MOUTH, DEFAULT_NOSE)
        );
        // A skin tone is a colour like the others: upper-cased, a bad one reads as the theme's face.
        for (given, want) in [
            (json!("#a86e48"), Some("#A86E48")),
            (json!("tan"), None),
            (json!(null), None),
        ] {
            let mut s: Settings =
                serde_json::from_value(json!({ "appearance": { "skin": given } })).unwrap();
            s.normalize();
            assert_eq!(s.appearance.skin.as_deref(), want);
        }
        // Turned off stays off.
        let mut s: Settings =
            serde_json::from_value(json!({ "appearance": { "mouth": "none" } })).unwrap();
        s.normalize();
        assert_eq!(s.appearance.mouth, "none");
    }

    #[test]
    fn custom_colour_is_checked_and_upper_cased() {
        for (given, want) in [
            ("#ff8800", "#FF8800"),
            ("#FF8800", "#FF8800"),
            ("#f80", "#5EF6F0"),
            ("ff8800", "#5EF6F0"),
            ("#gg8800", "#5EF6F0"),
            ("#ff88001", "#5EF6F0"),
            ("", "#5EF6F0"),
            ("#é12345", "#5EF6F0"),
        ] {
            let mut s: Settings =
                serde_json::from_value(json!({ "eyes": { "customColour": given } })).unwrap();
            s.normalize();
            assert_eq!(s.eyes.custom_colour, want, "{given}");
        }
    }

    #[test]
    fn collapse_seconds_out_of_range_read_as_the_default() {
        for (seconds, want) in [
            (0, 30),
            (4, 30),
            (5, 5),
            (180, 180),
            (1800, 1800),
            (1801, 30),
        ] {
            let mut settings: Settings =
                serde_json::from_value(json!({ "eyes": { "collapseSeconds": seconds } })).unwrap();
            settings.normalize();
            assert_eq!(settings.eyes.collapse_seconds, want, "{seconds}");
        }
        // Hand edits the type can't hold read as the default too, and keep the rest of the file.
        for seconds in [
            json!(70000),
            json!(-1),
            json!(30.5),
            json!("60"),
            Value::Null,
        ] {
            let settings: Settings = serde_json::from_value(
                json!({ "eyes": { "size": "large", "collapseSeconds": seconds } }),
            )
            .unwrap();
            assert_eq!(settings.eyes.collapse_seconds, 30, "{seconds}");
            assert_eq!(settings.eyes.size, "large");
        }
        let old: Settings = serde_json::from_value(json!({ "eyes": { "size": "small" } })).unwrap();
        assert!(old.eyes.auto_collapse);
        assert_eq!(old.eyes.collapse_seconds, 30);
    }

    #[test]
    fn unknown_fields_are_preserved() {
        let input = json!({
            "futureFlag": { "a": 1 },
            "hotkeys": { "summon": "F13", "futureKey": "Ctrl+Alt+P" },
            "eyes": { "hidden": true, "positions": { "sig": { "x": 1.0, "y": 2.0 } }, "size": "big" },
        });
        let settings: Settings = serde_json::from_value(input).unwrap();
        assert_eq!(settings.hotkeys.summon, "F13");
        let back = serde_json::to_value(&settings).unwrap();
        assert_eq!(back["futureFlag"], json!({ "a": 1 }));
        assert_eq!(back["hotkeys"]["futureKey"], "Ctrl+Alt+P");
        assert_eq!(back["eyes"]["size"], "big");
        assert_eq!(
            back["eyes"]["positions"]["sig"],
            json!({ "x": 1.0, "y": 2.0 })
        );
    }

    #[test]
    fn normalize_pads_actions() {
        let mut settings = Settings::default();
        settings.actions.truncate(2);
        settings.hotkeys.actions = vec!["F1".into()];
        settings.normalize();
        assert_eq!(settings.actions.len(), 5);
        assert_eq!(settings.actions[4].name, "Do it");
        assert_eq!(
            settings.hotkeys.actions,
            ["F1", "Ctrl+Alt+2", "Ctrl+Alt+3", "Ctrl+Alt+4", "Ctrl+Alt+5"]
        );
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::default();
        settings.leader_key = Some("F13".into());
        settings.extra.insert("other".into(), json!(true));
        save(dir.path(), &settings).unwrap();
        assert!(!dir.path().join("settings.json.tmp").exists());
        assert_eq!(load(dir.path()), settings);
    }

    #[test]
    fn missing_file_gives_defaults_and_bad_file_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), Settings::default());
        fs::write(path(dir.path()), "{ not json").unwrap();
        assert_eq!(load(dir.path()), Settings::default());
        assert!(dir.path().join("settings.json.bad").exists());
    }

    fn touched() -> Settings {
        let mut s = Settings::default();
        s.actions.clear();
        s.hotkeys.summon = "Ctrl+K".into();
        s.leader_key = Some("F13".into());
        s.eyes.size = "large".into();
        s.eyes.eye_colour = "pink".into();
        s.appearance.hair = "bob".into();
        s.appearance.beard_colour = Some("#112233".into());
        s.eyes
            .positions
            .insert("sig".into(), Point { x: 1.0, y: 2.0 });
        s.launch_at_login = false;
        s.updates = "notify".into();
        s.extra.insert("future".into(), json!("kept"));
        s
    }

    #[test]
    fn normalize_resets_unknown_values() {
        let mut s = Settings::default();
        s.updates = "sometimes".into();
        s.actions[0].output = "email".into();
        s.normalize();
        assert_eq!(s.updates, DEFAULT_UPDATES);
        assert_eq!(s.actions[0].output, "replace");
        s.updates = "off".into();
        s.normalize();
        assert_eq!(s.updates, "off");
    }

    #[test]
    fn hand_typed_strings_load_instead_of_failing() {
        let s: Settings = serde_json::from_str(r#"{"launchAtLogin": "False"}"#).unwrap();
        assert!(!s.launch_at_login);
        let s: Settings = serde_json::from_str(r#"{"launchAtLogin": "yes"}"#).unwrap();
        assert!(s.launch_at_login);
    }

    #[test]
    fn reset_page_changes_only_that_page() {
        let t = touched();
        let d = Settings::default();
        let r = |scope| reset(&t, scope).unwrap();

        let s = r("actions");
        assert_eq!(s.actions, d.actions);
        assert_eq!(s.hotkeys.summon, "Ctrl+K");

        let s = r("keys");
        assert_eq!(s.hotkeys, d.hotkeys);
        assert_eq!(s.leader_key.as_deref(), Some(DEFAULT_LEADER));
        assert!(s.actions.is_empty());

        let s = r("appearance");
        assert_eq!(s.appearance, d.appearance);
        assert_eq!(s.eyes.eye_colour, d.eyes.eye_colour);
        assert_eq!(s.eyes.size, d.eyes.size);
        assert_eq!(s.eyes.positions.len(), 1);
        assert_eq!(s.leader_key.as_deref(), Some("F13"));

        let s = r("app");
        assert!(s.launch_at_login);
        assert_eq!(s.updates, d.updates);
        assert_eq!(s.eyes.size, "large");

        for scope in RESET_SCOPES {
            assert_eq!(
                r(scope).extra.get("future"),
                Some(&json!("kept")),
                "{scope}"
            );
        }
    }

    #[test]
    fn reset_all_keeps_only_unknown_fields() {
        let s = reset(&touched(), "all").unwrap();
        let mut expect = Settings::default();
        expect.extra.insert("future".into(), json!("kept"));
        assert_eq!(s, expect);
        assert!(s.eyes.positions.is_empty());
    }

    #[test]
    fn reset_unknown_scope_errors() {
        assert!(reset(&Settings::default(), "nope").is_err());
    }
}
