//! The mood tag. Hermes's model is asked, through Hermes's own platform hint setting
//! (`HINT_KEY`), to begin each reply with `[mood:<name>]`; the face shows that mood. The tag
//! is taken out of the text here, while it streams, so it never shows.

/// The moods the face draws (`Mood` in `ui/src/lib/protocol.ts`).
pub const MOODS: &[&str] = &[
    "happy",
    "hearts",
    "neutral",
    "sad",
    "surprised",
    "thinking",
    "curious",
    "confused",
    "proud",
    "excited",
    "annoyed",
    "embarrassed",
    "bored",
    "wink",
    "angry",
    "scared",
    "disgusted",
    "sorry",
    "grateful",
    "calm",
    "laughing",
    "amazed",
    "determined",
    "nervous",
    "sympathetic",
    "disappointed",
    "frustrated",
    "dizzy",
    "sleepy",
];

/// The Hermes config key Odysseus keeps `HINT` in: text Hermes adds to the system prompt of
/// sessions on one platform (`agent/system_prompt.py`, `_resolve_platform_hint`). ACP chats run
/// on Hermes's `local` platform (their sessions' `source` is `local`), not on `acp`: a hint kept
/// under `acp` never reaches the model.
pub const HINT_KEY: &str = "platform_hints.local.append";

/// Hermes's own "said it would act, then stopped" guard. Its default (`auto`) runs it only for
/// Codex-style models; Odysseus's models narrate an action and end the turn without the tool call
/// ("I'll check the monitors…"), so the companion's home turns it on for every model.
pub const ACT_GUARD: (&str, &str) = ("agent.intent_ack_continuation", "true");

/// What the marker in the Hermes home holds once `hint` is written under `HINT_KEY` (and
/// `ACT_GUARD` set): all of it, so a new key, value or hint writes again.
pub fn marker_text(hint: &str) -> String {
    let (key, value) = ACT_GUARD;
    format!("{HINT_KEY}\n{hint}\n{key}={value}")
}

/// What the model is told. One line: it goes through `hermes config set`.
pub fn hint() -> String {
    format!(
        "You are shown to the user as an animated face. Begin every reply with one hidden mood \
         tag written exactly as [mood:NAME] (for example [mood:sad]), where NAME is one of: {}. Pick the one that fits the feeling of your \
         reply (neutral when none fits). The app removes the tag before the user sees the reply, \
         so never mention or explain it. When you say you will do something, do it in the same \
         reply with your tools: never end a reply on a promise to act.",
        MOODS.join(", ")
    )
}

const MAX_NAME: usize = 24;

enum Scan {
    /// Could still become a tag: wait for more text.
    Partial,
    /// Not a tag.
    No,
    /// A tag naming `mood`, ending at byte `end`.
    Tag { mood: String, end: usize },
}

/// A tag is `[mood:NAME]`, or a bare `[NAME]` when NAME is one of `MOODS`: models sometimes drop
/// the `mood:` and write `[sympathetic]`, which must not show either.
fn scan(text: &str) -> Scan {
    let t = text.trim_start();
    let lead = text.len() - t.len();
    if t.is_empty() {
        return Scan::Partial;
    }
    let Some(body) = t.strip_prefix('[') else {
        return Scan::No;
    };
    let mut prefixed = false;
    let mut start = 0;
    for (i, c) in body.char_indices() {
        if c == ']' {
            let name = body[start..i].trim().to_ascii_lowercase();
            if name.is_empty() || (!prefixed && !MOODS.contains(&name.as_str())) {
                return Scan::No;
            }
            return Scan::Tag {
                mood: name,
                end: lead + 1 + i + 1,
            };
        }
        if c == ':' && !prefixed && body[..i].trim().eq_ignore_ascii_case("mood") {
            prefixed = true;
            start = i + 1;
            continue;
        }
        if i - start >= MAX_NAME || !(c.is_ascii_alphabetic() || matches!(c, '-' | '_' | ' ')) {
            return Scan::No;
        }
    }
    Scan::Partial
}

/// Takes the mood tag off the start of one message as it streams in chunks.
pub struct MoodFilter {
    /// At the start of the message: a tag may still come.
    head: bool,
    /// Text held back while it could be the start of a tag.
    pending: String,
    /// A tag was just taken off: the whitespace after it goes too.
    skip_space: bool,
    mood: Option<String>,
}

impl Default for MoodFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl MoodFilter {
    pub fn new() -> Self {
        Self {
            head: true,
            pending: String::new(),
            skip_space: false,
            mood: None,
        }
    }

    /// One chunk in; the text to show out (empty while a tag may be coming).
    pub fn feed(&mut self, chunk: &str) -> String {
        let text = if self.head {
            self.pending.push_str(chunk);
            match scan(&self.pending) {
                Scan::Partial => return String::new(),
                Scan::No => {
                    self.head = false;
                    std::mem::take(&mut self.pending)
                }
                Scan::Tag { mood, end } => {
                    self.head = false;
                    self.skip_space = true;
                    self.mood = Some(mood);
                    let rest = self.pending[end..].to_string();
                    self.pending.clear();
                    rest
                }
            }
        } else {
            chunk.to_string()
        };
        if self.skip_space {
            let rest = text.trim_start();
            if rest.is_empty() {
                return String::new();
            }
            self.skip_space = false;
            return rest.to_string();
        }
        text
    }

    /// The message ended: what was held back, if anything.
    pub fn finish(&mut self) -> String {
        self.head = false;
        std::mem::take(&mut self.pending)
    }

    /// A new message starts: look for a tag again. Call `finish` first.
    pub fn restart(&mut self) {
        self.head = true;
        self.skip_space = false;
        self.pending.clear();
    }

    /// The mood of the last tag taken off, once.
    pub fn take_mood(&mut self) -> Option<String> {
        self.mood.take()
    }
}

/// A whole text: its mood tag, if any, and the text without it.
pub fn strip(text: &str) -> (Option<String>, String) {
    let mut filter = MoodFilter::new();
    let mut out = filter.feed(text);
    out.push_str(&filter.finish());
    (filter.take_mood(), out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(chunks: &[&str]) -> (Option<String>, String) {
        let mut f = MoodFilter::new();
        let mut out = String::new();
        let mut shown = Vec::new();
        for c in chunks {
            let piece = f.feed(c);
            shown.push(out.clone() + &piece);
            out.push_str(&piece);
        }
        out.push_str(&f.finish());
        for s in shown {
            assert!(
                !s.contains("[mood"),
                "the tag showed while streaming: {s:?}"
            );
        }
        (f.take_mood(), out)
    }

    #[test]
    fn a_whole_tag_comes_off() {
        assert_eq!(
            strip("[mood:proud] Done, all tests pass."),
            (Some("proud".into()), "Done, all tests pass.".into())
        );
    }

    #[test]
    fn a_tag_split_across_chunks_never_shows() {
        let (mood, text) = stream(&["[", "mo", "od:exc", "ited]", "\n\n", "Yes!", " Great."]);
        assert_eq!(mood.as_deref(), Some("excited"));
        assert_eq!(text, "Yes! Great.");
    }

    #[test]
    fn leading_blank_lines_and_case_are_allowed() {
        assert_eq!(
            strip("\n\n[Mood: Laughing ]Ha."),
            (Some("laughing".into()), "Ha.".into())
        );
    }

    #[test]
    fn text_without_a_tag_is_untouched() {
        assert_eq!(stream(&["Hello", " there"]), (None, "Hello there".into()));
        assert_eq!(strip("[link](x) here"), (None, "[link](x) here".into()));
        assert_eq!(strip("[m]"), (None, "[m]".into()));
    }

    #[test]
    fn a_tag_later_in_the_text_stays() {
        assert_eq!(strip("Hi [mood:sad]"), (None, "Hi [mood:sad]".into()));
    }

    #[test]
    fn an_unfinished_tag_is_given_back_at_the_end() {
        assert_eq!(stream(&["[mood:ha"]), (None, "[mood:ha".into()));
        assert_eq!(
            strip("[mood:this is far too long to be any mood name] x").1,
            "[mood:this is far too long to be any mood name] x"
        );
    }

    #[test]
    fn unknown_names_still_come_off_for_the_ui_to_judge() {
        assert_eq!(strip("[mood:smug] ok"), (Some("smug".into()), "ok".into()));
    }

    #[test]
    fn a_bare_known_mood_is_a_tag_but_other_brackets_stay() {
        assert_eq!(
            strip("[sympathetic] I hear you."),
            (Some("sympathetic".into()), "I hear you.".into())
        );
        assert_eq!(
            stream(&["[Sym", "pathetic]", " I hear you."]),
            (Some("sympathetic".into()), "I hear you.".into())
        );
        assert_eq!(strip("[note] keep"), (None, "[note] keep".into()));
        assert_eq!(strip("[smug] keep"), (None, "[smug] keep".into()));
    }

    #[test]
    fn restart_finds_a_tag_in_the_next_message() {
        let mut f = MoodFilter::new();
        assert_eq!(f.feed("[mood:thinking] Let me look."), "Let me look.");
        assert_eq!(f.take_mood().as_deref(), Some("thinking"));
        f.finish();
        f.restart();
        assert_eq!(f.feed("[mood:proud]Found it."), "Found it.");
        assert_eq!(f.take_mood().as_deref(), Some("proud"));
    }

    #[test]
    fn the_hint_is_one_line_and_starts_with_plain_text() {
        let h = hint();
        assert!(!h.contains('\n'));
        // `hermes config set` parses a value starting with [ or { as YAML.
        assert!(h.starts_with(|c: char| c.is_ascii_alphabetic()));
        assert!(h.contains("sleepy"));
    }

    #[test]
    fn the_hint_goes_to_the_local_platform_and_the_marker_names_the_key() {
        // ACP chats are Hermes `local` sessions; `acp` hints never reach the model.
        assert_eq!(HINT_KEY, "platform_hints.local.append");
        let old_marker = hint();
        assert_ne!(marker_text(&hint()), old_marker);
        assert!(marker_text(&hint()).starts_with("platform_hints.local.append\n"));
    }

    #[test]
    fn the_act_guard_is_on_for_every_model_and_in_the_marker() {
        // Hermes reads "true" as on for every api mode ("auto" = Codex-style models only).
        assert_eq!(ACT_GUARD, ("agent.intent_ack_continuation", "true"));
        assert!(marker_text(&hint()).ends_with("\nagent.intent_ack_continuation=true"));
        assert!(hint().contains("never end a reply on a promise to act"));
    }

    #[test]
    fn moods_match_the_ui_list() {
        let ts = include_str!("../../../ui/src/lib/protocol.ts");
        let start = ts.find("export type Mood =").expect("Mood type");
        let end = start + ts[start..].find(';').expect("end of Mood");
        let ui: Vec<&str> = ts[start..end].split('"').skip(1).step_by(2).collect();
        assert_eq!(ui, MOODS);
    }
}
