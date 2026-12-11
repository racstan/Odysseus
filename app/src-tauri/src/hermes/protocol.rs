//! The messages between the UI and the shell's Hermes bridge. `app/ui/src/lib/protocol.ts` is the
//! source of truth; this file mirrors it with serde (tagged by `type`, camelCase fields).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::capture::{ImageAttachment, NowLine};

/// `ErrorKind`: auth is no or bad provider credentials; hermes is Hermes missing, failed or dead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Auth,
    Network,
    Model,
    Hermes,
}

/// `PermissionOption::kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionKind {
    Allow,
    Deny,
}

/// One choice of a permission prompt, in Hermes's order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionOption {
    pub id: String,
    pub label: String,
    pub kind: OptionKind,
}

/// Where the shell is with Hermes (`HermesState`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum HermesState {
    Missing {
        install_url: String,
    },
    Starting {
        first_run: bool,
    },
    Ready {
        version: String,
    },
    Failed {
        message: String,
        retry_in_ms: Option<u64>,
    },
}

/// `thread_changed` reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadReason {
    Clear,
    Restore,
    Resume,
}

/// What an action does with its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionOutput {
    Replace,
    Show,
    Agent,
}

/// `ActionSpec`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionSpec {
    pub name: String,
    pub prompt: String,
    pub output: ActionOutput,
    pub use_thread_context: bool,
}

/// Shell to UI (`Event`), sent on the "hermes" webview event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    Status(HermesState),
    ThinkingChanged {
        level: String,
        levels: Vec<String>,
    },
    /// The model the current thread uses (`provider:model`); empty when Hermes names none.
    ModelChanged {
        model: String,
    },
    /// Hermes's background review saved something (a memory, a skill): its summary.
    Learned {
        text: String,
    },
    Thinking {
        id: String,
    },
    TextDelta {
        id: String,
        delta: String,
    },
    ThinkingDelta {
        id: String,
        delta: String,
    },
    ToolStart {
        id: String,
        tool_call_id: String,
        name: String,
        summary: String,
    },
    ToolEnd {
        id: String,
        tool_call_id: String,
        ok: bool,
        summary: String,
        /// A small screenshot of what Hermes saw (a `data:image/png;base64,` URL).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image: Option<String>,
        /// Where Hermes saved that screenshot; the shell turns it into `image` before sending.
        #[serde(skip)]
        image_path: Option<String>,
    },
    /// One line Hermes printed while installing the computer-use driver.
    InstallProgress {
        line: String,
    },
    ReplyEnd {
        id: String,
        text: String,
        aborted: bool,
        /// The mood tag the model began its reply with (`mood`); the face judges the name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mood: Option<String>,
    },
    /// A reply that outlived a restart of `hermes-acp` goes on: `text` is what it said so far,
    /// and its deltas and end follow as usual.
    ReplyResumed {
        id: String,
        text: String,
    },
    Context {
        tokens: u64,
        context_window: u64,
        percent: f64,
    },
    ThreadChanged {
        reason: ThreadReason,
        session_id: String,
        title: Option<String>,
    },
    Title {
        session_id: String,
        title: String,
    },
    ActionDelta {
        id: String,
        delta: String,
    },
    ActionEnd {
        id: String,
        text: String,
        output: ActionOutput,
        aborted: bool,
        /// The mood tag the model began its reply with (`mood`); the face judges the name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mood: Option<String>,
    },
    Permission {
        request_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        options: Vec<PermissionOption>,
    },
    PermissionClosed {
        request_id: String,
    },
    Error {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        error_kind: ErrorKind,
        message: String,
    },
    Notice {
        text: String,
        at: u64,
    },
    /// A Hermes setting or add-on changed through the admin bridge: an open Settings window
    /// reads it again.
    SettingsChanged,
}

/// UI to shell (`Command`). The shell itself sends `RunAction` from an action hotkey.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    Prompt {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        now: Option<NowLine>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        images: Option<Vec<ImageAttachment>>,
    },
    Cancel,
    Clear,
    SetThinking {
        level: String,
    },
    Transcript,
    HistoryList {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        query: Option<String>,
    },
    HistoryRead {
        session_id: String,
    },
    HistoryRestore {
        session_id: String,
    },
    /// Deletes a past chat for good: `hermes sessions delete <id> --yes`. Not the current one.
    HistoryDelete {
        session_id: String,
    },
    RunAction {
        id: String,
        action: ActionSpec,
        text: String,
    },
    CredentialsOffer,
    CredentialsCopy,
    Restart,
    HermesSettings,
    /// The Settings read again with Hermes's model lists fetched afresh (`HermesSettings`).
    ModelsRefresh,
    ModelSet {
        provider: String,
        model: String,
    },
    SignIn {
        provider: String,
    },
    MemorySet {
        on: bool,
    },
    ApprovalsSet {
        mode: ApprovalMode,
    },
    /// The thinking level new threads start with (`agent.reasoning_effort`).
    ThinkingDefaultSet {
        level: String,
    },
    ComputerUse,
    ComputerUseSet {
        on: bool,
    },
    ComputerUseInstall,
    TasksList,
    TaskSet {
        id: String,
        action: TaskAction,
    },
    AddonsList {
        kind: AddonKind,
    },
    AddonSet {
        kind: AddonKind,
        name: String,
        enabled: bool,
    },
    AddonRemove {
        kind: AddonKind,
        name: String,
    },
    AddonBrowse {
        kind: AddonKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        query: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<u32>,
    },
    AddonInstall {
        kind: AddonKind,
        identifier: String,
    },
    /// The slash-command and skill catalog (`commands.catalog`) from Hermes's gateway.
    SlashCatalog,
}

impl Command {
    /// Commands the admin bridge answers (`admin`, `manage`): they need `hermes.exe` and its
    /// gateway, not the ACP link.
    pub fn is_admin(&self) -> bool {
        matches!(
            self,
            Command::HermesSettings
                | Command::ModelsRefresh
                | Command::ModelSet { .. }
                | Command::SignIn { .. }
                | Command::MemorySet { .. }
                | Command::ApprovalsSet { .. }
                | Command::ThinkingDefaultSet { .. }
                | Command::ComputerUse
                | Command::ComputerUseSet { .. }
                | Command::ComputerUseInstall
                | Command::TasksList
                | Command::TaskSet { .. }
                | Command::AddonsList { .. }
                | Command::AddonSet { .. }
                | Command::AddonRemove { .. }
                | Command::AddonBrowse { .. }
                | Command::AddonInstall { .. }
                | Command::SlashCatalog
        )
    }

    /// Whether the command changes something Hermes keeps (so open Settings windows refresh).
    pub fn changes_settings(&self) -> bool {
        self.is_admin()
            && !matches!(
                self,
                Command::HermesSettings
                    | Command::ModelsRefresh
                    | Command::TasksList
                    | Command::ComputerUse
                    | Command::ComputerUseInstall
                    | Command::AddonsList { .. }
                    | Command::AddonBrowse { .. }
                    | Command::SignIn { .. }
                    | Command::SlashCatalog
            )
    }

    /// Whether the agent only reads the change when it starts: Hermes is reloaded. A task
    /// is run by the gateway as it is, so pausing one needs no reload; the default thinking level
    /// is set on the live thread through the link, and a new thread reads it as it opens.
    pub fn needs_reload(&self) -> bool {
        self.changes_settings()
            && !matches!(
                self,
                Command::TaskSet { .. } | Command::ThinkingDefaultSet { .. }
            )
    }

    /// Whether the command needs the ACP link (a running Hermes agent).
    pub fn needs_link(&self) -> bool {
        !(self.is_admin()
            || matches!(
                self,
                Command::Restart
                    | Command::CredentialsOffer
                    | Command::CredentialsCopy
                    | Command::HistoryDelete { .. }
            ))
    }
}

/// The computer-use driver (`cua-driver`) as Hermes reports it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComputerUseDriver {
    pub installed: bool,
    pub version: Option<String>,
    /// Why it can't be used when it is neither plainly installed nor plainly missing.
    pub problem: Option<String>,
}

/// The answer to `computer_use` / `computer_use_install`: whether Hermes may use the computer
/// and the state of its driver.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComputerUseInfo {
    pub on: bool,
    pub driver: ComputerUseDriver,
}

/// When Hermes asks before running something (`approvals.mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    Manual,
    Smart,
    Off,
}

impl ApprovalMode {
    /// The value in Hermes's `config.yaml`.
    pub fn config_value(self) -> &'static str {
        match self {
            ApprovalMode::Manual => "manual",
            ApprovalMode::Smart => "smart",
            ApprovalMode::Off => "off",
        }
    }
}

/// What `task_set` does to a scheduled task.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskAction {
    Pause,
    Resume,
    Remove,
}

impl TaskAction {
    /// The `cron.manage` action.
    pub fn gateway_action(self) -> &'static str {
        match self {
            TaskAction::Pause => "pause",
            TaskAction::Resume => "resume",
            TaskAction::Remove => "remove",
        }
    }
}

/// The four kinds of add-on (GLOSSARY: Add-on).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AddonKind {
    Plugins,
    Skills,
    Mcp,
    Toolsets,
}

/// The model Hermes uses by default (`ModelChoice`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelChoice {
    pub provider: String,
    pub model: String,
}

/// One provider Hermes can use (`ProviderInfo`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub slug: String,
    pub name: String,
    /// Hermes has credentials for it.
    pub authenticated: bool,
    pub current: bool,
    pub models: Vec<String>,
}

/// The `hermes_settings` answer (`HermesSettings`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HermesSettings {
    pub model: ModelChoice,
    pub providers: Vec<ProviderInfo>,
    pub memory: bool,
    pub approvals: ApprovalMode,
    /// The thinking level new threads start with; "medium" when Hermes has none set.
    pub thinking: String,
    /// The model the current thread uses (`provider:model`), when Hermes names one; filled from
    /// the ACP link, not from the config.
    #[serde(
        default,
        rename = "threadModel",
        skip_serializing_if = "Option::is_none"
    )]
    pub thread_model: Option<String>,
}

/// One scheduled task, as `tasks_list` answers (`TaskInfo`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskInfo {
    pub id: String,
    pub name: String,
    pub schedule: String,
    pub paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_run: Option<String>,
}

/// One installed add-on, as `addons_list` answers (`AddonInfo`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonInfo {
    /// What the UI sends back in `addon_set` and `addon_remove`.
    pub id: String,
    /// What the UI shows.
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub removable: bool,
    pub source: String,
}

/// One add-on Hermes offers to install, as `addon_browse` answers (`AddonHit`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonHit {
    pub name: String,
    pub description: String,
    /// What `addon_install` takes.
    pub identifier: String,
    pub installed: bool,
}

/// A page of `addon_browse` hits (`AddonPage`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonPage {
    pub items: Vec<AddonHit>,
    pub page: u32,
    pub total_pages: u32,
}

/// One row of the transcript (`TranscriptItem`), built by the shell from a Hermes session's updates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum TranscriptItem {
    User {
        id: String,
        text: String,
        images: u32,
        /// Sent while a reply ran, to steer it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        steered: bool,
        at: u64,
    },
    Assistant {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        aborted: bool,
        at: u64,
    },
    Tool {
        id: String,
        name: String,
        summary: String,
        ok: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        at: u64,
    },
    Error {
        id: String,
        error_kind: ErrorKind,
        message: String,
        at: u64,
    },
    Notice {
        id: String,
        text: String,
        at: u64,
    },
}

/// `HistoryEntry::kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryKind {
    Thread,
    Action,
}

/// A Hermes session, as History lists it (`HistoryEntry`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub kind: HistoryKind,
    pub title: String,
    /// ms since epoch; 0 when Hermes gives none.
    pub updated_at: u64,
    pub current: bool,
}

/// `SlashCommandEntry::kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlashCommandKind {
    Command,
    Skill,
    Plugin,
    User,
}

/// `SlashCommandEntry::argument_mode`: how arguments behave in the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlashArgumentMode {
    Options,
    Text,
    Mixed,
}

/// One slash command, skill, plugin command or user command Hermes offers (`SlashCommandEntry`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlashCommandEntry {
    pub name: String,
    pub description: String,
    pub aliases: Vec<String>,
    pub subcommands: Vec<String>,
    pub kind: SlashCommandKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argument_mode: Option<SlashArgumentMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_subcommands: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

/// Hermes's slash-command catalog (`SlashCatalog`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlashCatalog {
    pub commands: Vec<SlashCommandEntry>,
    pub retired: BTreeMap<String, String>,
}

/// The answer to a `permission` Event. `option_id` null means dismissed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub request_id: String,
    pub option_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn status_flattens_the_state() {
        let event = Event::Status(HermesState::Failed {
            message: "Hermes bridge not built yet".into(),
            retry_in_ms: None,
        });
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(
            value,
            json!({ "type": "status", "state": "failed",
                    "message": "Hermes bridge not built yet", "retryInMs": null })
        );
        assert_eq!(serde_json::from_value::<Event>(value).unwrap(), event);
        let missing = json!({ "type": "status", "state": "missing", "installUrl": "https://x" });
        assert_eq!(
            serde_json::from_value::<Event>(missing).unwrap(),
            Event::Status(HermesState::Missing {
                install_url: "https://x".into()
            })
        );
    }

    #[test]
    fn events_use_camel_case_fields() {
        let event = Event::ToolStart {
            id: "p1".into(),
            tool_call_id: "t1".into(),
            name: "terminal".into(),
            summary: "echo hi".into(),
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({ "type": "tool_start", "id": "p1", "toolCallId": "t1",
                    "name": "terminal", "summary": "echo hi" })
        );
        let end: Event = serde_json::from_value(json!({
            "type": "action_end", "id": "a", "text": "x", "output": "replace", "aborted": false
        }))
        .unwrap();
        assert_eq!(
            end,
            Event::ActionEnd {
                id: "a".into(),
                text: "x".into(),
                output: ActionOutput::Replace,
                aborted: false,
                mood: None
            }
        );
    }

    #[test]
    fn permission_events_leave_out_empty_fields() {
        let event = Event::Permission {
            request_id: "r".into(),
            id: None,
            title: "Run a command".into(),
            detail: None,
            options: vec![PermissionOption {
                id: "allow_once".into(),
                label: "Allow once".into(),
                kind: OptionKind::Allow,
            }],
        };
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(
            value,
            json!({ "type": "permission", "requestId": "r", "title": "Run a command",
                    "options": [{ "id": "allow_once", "label": "Allow once", "kind": "allow" }] })
        );
        assert_eq!(serde_json::from_value::<Event>(value).unwrap(), event);
    }

    #[test]
    fn commands_read_what_the_ui_sends() {
        let prompt: Command = serde_json::from_value(json!({
            "type": "prompt", "id": "p", "text": "hi",
            "now": { "app": "code.exe", "windowTitle": "x" },
            "images": [{ "data": "AAAA", "mimeType": "image/png" }]
        }))
        .unwrap();
        let Command::Prompt {
            text, now, images, ..
        } = prompt
        else {
            panic!()
        };
        assert_eq!(text, "hi");
        assert_eq!(now.unwrap().app.as_deref(), Some("code.exe"));
        assert_eq!(images.unwrap().len(), 1);

        let history: Command =
            serde_json::from_value(json!({ "type": "history_read", "sessionId": "s1" })).unwrap();
        assert_eq!(
            history,
            Command::HistoryRead {
                session_id: "s1".into()
            }
        );
        let cancel: Command = serde_json::from_value(json!({ "type": "cancel" })).unwrap();
        assert_eq!(cancel, Command::Cancel);
        let list: Command = serde_json::from_value(json!({ "type": "history_list" })).unwrap();
        assert_eq!(list, Command::HistoryList { query: None });
        let delete: Command =
            serde_json::from_value(json!({ "type": "history_delete", "sessionId": "s1" })).unwrap();
        assert_eq!(
            delete,
            Command::HistoryDelete {
                session_id: "s1".into()
            }
        );
        // Hermes's command line deletes it, so it works with no agent running.
        assert!(!delete.needs_link() && !delete.is_admin());
    }

    #[test]
    fn settings_commands_read_what_the_ui_sends() {
        let model: Command = serde_json::from_value(
            json!({ "type": "model_set", "provider": "openrouter", "model": "x/y" }),
        )
        .unwrap();
        assert!(model.is_admin() && model.needs_reload() && !model.needs_link());
        let task: Command =
            serde_json::from_value(json!({ "type": "task_set", "id": "abc", "action": "pause" }))
                .unwrap();
        assert!(task.changes_settings() && !task.needs_reload());
        let approvals: Command =
            serde_json::from_value(json!({ "type": "approvals_set", "mode": "smart" })).unwrap();
        assert_eq!(
            approvals,
            Command::ApprovalsSet {
                mode: ApprovalMode::Smart
            }
        );
        let thinking: Command =
            serde_json::from_value(json!({ "type": "thinking_default_set", "level": "high" }))
                .unwrap();
        assert!(thinking.is_admin() && thinking.changes_settings() && !thinking.needs_reload());
        let refresh: Command = serde_json::from_value(json!({ "type": "models_refresh" })).unwrap();
        assert!(refresh.is_admin() && !refresh.changes_settings());
        let browse: Command = serde_json::from_value(
            json!({ "type": "addon_browse", "kind": "mcp", "query": "wiki" }),
        )
        .unwrap();
        assert_eq!(
            browse,
            Command::AddonBrowse {
                kind: AddonKind::Mcp,
                query: Some("wiki".into()),
                page: None
            }
        );
        assert!(!browse.changes_settings());
        assert!(Command::Cancel.needs_link() && !Command::Restart.needs_link());
        let info = AddonInfo {
            id: "a".into(),
            name: "A".into(),
            description: String::new(),
            enabled: true,
            removable: false,
            source: "user".into(),
        };
        assert_eq!(serde_json::to_value(&info).unwrap()["removable"], false);
        let event = serde_json::to_value(Event::SettingsChanged).unwrap();
        assert_eq!(event, json!({ "type": "settings_changed" }));
    }

    #[test]
    fn run_action_round_trips() {
        let command = Command::RunAction {
            id: "action-1".into(),
            action: ActionSpec {
                name: "Rewrite".into(),
                prompt: "Rewrite it".into(),
                output: ActionOutput::Replace,
                use_thread_context: false,
            },
            text: "hello".into(),
        };
        let value = serde_json::to_value(&command).unwrap();
        assert_eq!(value["action"]["useThreadContext"], false);
        assert_eq!(serde_json::from_value::<Command>(value).unwrap(), command);
    }

    #[test]
    fn transcript_items_match_the_ui_shapes() {
        let user = TranscriptItem::User {
            id: "t1".into(),
            text: "hi".into(),
            images: 0,
            steered: true,
            at: 5,
        };
        assert_eq!(
            serde_json::to_value(&user).unwrap(),
            json!({ "kind": "user", "id": "t1", "text": "hi", "images": 0, "steered": true, "at": 5 })
        );
        let tool = TranscriptItem::Tool {
            id: "t2".into(),
            name: "terminal".into(),
            summary: "echo hi".into(),
            ok: None,
            detail: None,
            at: 6,
        };
        assert_eq!(
            serde_json::to_value(&tool).unwrap(),
            json!({ "kind": "tool", "id": "t2", "name": "terminal", "summary": "echo hi", "ok": null, "at": 6 })
        );
        let error = TranscriptItem::Error {
            id: "t3".into(),
            error_kind: ErrorKind::Auth,
            message: "no key".into(),
            at: 7,
        };
        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            json!({ "kind": "error", "id": "t3", "errorKind": "auth", "message": "no key", "at": 7 })
        );
    }

    #[test]
    fn answers_may_be_dismissed() {
        let answer: Answer =
            serde_json::from_value(json!({ "requestId": "r", "optionId": null })).unwrap();
        assert_eq!(answer.option_id, None);
    }
}

#[cfg(test)]
mod computer_use_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn computer_use_commands_are_admin_and_only_the_switch_reloads() {
        let ask: Command = serde_json::from_value(json!({ "type": "computer_use" })).unwrap();
        let set: Command =
            serde_json::from_value(json!({ "type": "computer_use_set", "on": true })).unwrap();
        let install: Command =
            serde_json::from_value(json!({ "type": "computer_use_install" })).unwrap();
        assert!(ask.is_admin() && !ask.changes_settings() && !ask.needs_link());
        assert!(set.changes_settings() && set.needs_reload());
        assert!(install.is_admin() && !install.changes_settings());
    }

    #[test]
    fn a_tool_end_carries_its_picture_but_never_its_path() {
        let event = Event::ToolEnd {
            id: "p".into(),
            tool_call_id: "c".into(),
            ok: true,
            summary: String::new(),
            image: Some("data:image/png;base64,AA".into()),
            image_path: Some("C:\\secret.png".into()),
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({ "type": "tool_end", "id": "p", "toolCallId": "c", "ok": true, "summary": "",
                    "image": "data:image/png;base64,AA" })
        );
        let line = Event::InstallProgress { line: "x".into() };
        assert_eq!(
            serde_json::to_value(&line).unwrap(),
            json!({ "type": "install_progress", "line": "x" })
        );
    }
}

#[cfg(test)]
mod slash_catalog_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slash_catalog_command_is_admin_and_does_not_reload() {
        let cmd: Command = serde_json::from_value(json!({ "type": "slash_catalog" })).unwrap();
        assert!(cmd.is_admin());
        assert!(!cmd.changes_settings());
        assert!(!cmd.needs_reload());
        assert!(!cmd.needs_link());
    }

    #[test]
    fn slash_catalog_uses_camel_case_and_omits_optional_none_fields() {
        let catalog = SlashCatalog {
            commands: vec![SlashCommandEntry {
                name: "/skills".into(),
                description: "Inspect skills".into(),
                aliases: vec![],
                subcommands: vec!["pending".into(), "approve".into()],
                kind: SlashCommandKind::Command,
                argument_mode: Some(SlashArgumentMode::Options),
                allowed_subcommands: Some(vec!["pending".into(), "approve".into()]),
                usage: None,
                origin: None,
            }],
            retired: [("/paste".into(), "Paste directly instead.".into())]
                .into_iter()
                .collect(),
        };
        let value = serde_json::to_value(&catalog).unwrap();
        assert_eq!(
            value,
            json!({
                "commands": [{
                    "name": "/skills",
                    "description": "Inspect skills",
                    "aliases": [],
                    "subcommands": ["pending", "approve"],
                    "kind": "command",
                    "argumentMode": "options",
                    "allowedSubcommands": ["pending", "approve"]
                }],
                "retired": {
                    "/paste": "Paste directly instead."
                }
            })
        );
    }
}
