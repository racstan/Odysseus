// Messages between the UI and the shell's Hermes bridge (app/src-tauri/src/hermes/).
//
// Hermes Agent is the whole backend (docs/adr/0001-hermes-is-the-whole-backend.md). The shell
// runs `hermes-acp` and talks ACP to it; the UI never sees ACP. It sends Commands to the shell
// and hears Events back:
//
//   UI → shell   Command   invoke("hermes_send", { message })    fire-and-forget
//                          invoke("hermes_call", { message })    resolves with the Result data
//   shell → UI   Event     the "hermes" webview event, to every window
//   UI → shell   Answer    invoke("hermes_answer", { answer })   for a `permission` Event
//
// This file holds types only and is the source of truth for both sides; the shell's
// hermes/protocol.rs mirrors it. docs/ARCHITECTURE.md describes the flows.

// ───────────────────────────── shared shapes ─────────────────────────────

/** A reasoning-effort value Hermes offers for the session ("default", "none", "low", …). */
export type ThinkingLevel = string;

export interface NowLine {
	app?: string;
	windowTitle?: string;
	selection?: string;
	/** What kind of thing is on the clipboard and how big, never its contents: "text, 120 words". */
	clipboard?: string;
}

export interface ImageAttachment {
	/** base64, no data: prefix */
	data: string;
	mimeType: "image/png" | "image/jpeg" | "image/webp";
}

/** The eyes' expression. Hermes sends none; the UI picks from what happened (error → sad, …). */
export type Mood =
	| "happy"
	| "hearts"
	| "neutral"
	| "sad"
	| "surprised"
	| "thinking"
	| "curious"
	| "confused"
	| "proud"
	| "excited"
	| "annoyed"
	| "embarrassed"
	| "bored"
	| "wink"
	| "angry"
	| "scared"
	| "disgusted"
	| "sorry"
	| "grateful"
	| "calm"
	| "laughing"
	| "amazed"
	| "determined"
	| "nervous"
	| "sympathetic"
	| "disappointed"
	| "frustrated"
	| "dizzy"
	| "sleepy";

/** auth: no or bad provider credentials. hermes: Hermes is missing, failed to start or died. */
export type ErrorKind = "auth" | "network" | "model" | "hermes";

/** One row of the transcript, built by the shell from the Hermes session's updates. */
export type TranscriptItem =
	| { kind: "user"; id: string; text: string; images: number; /** sent while a reply ran, to steer it */ steered?: true; at: number }
	| { kind: "assistant"; id: string; text: string; aborted?: boolean; at: number }
	| { kind: "tool"; id: string; name: string; summary: string; ok: boolean | null; detail?: string; at: number }
	| { kind: "error"; id: string; errorKind: ErrorKind; message: string; at: number }
	/** One line from the shell or Hermes ("Remembered: …", "Steered the reply"). */
	| { kind: "notice"; id: string; text: string; at: number };

/** A Hermes session, as History lists it. */
export interface HistoryEntry {
	/** The Hermes session id. */
	id: string;
	/** "action": a session the shell started for a replace/show action. */
	kind: "thread" | "action";
	title: string;
	/** ms since epoch; 0 when Hermes gives none. */
	updatedAt: number;
	/** The thread shown now. */
	current: boolean;
}

export interface ActionSpec {
	name: string;
	prompt: string;
	output: "replace" | "show" | "agent";
	/** replace/show: run in the current thread instead of a session of its own. */
	useThreadContext: boolean;
}

/** One choice of a permission prompt, in Hermes's order. */
export interface PermissionOption {
	/** ACP option id: "allow_once" | "allow_session" | "allow_always" | "deny" | "deny_always". */
	id: string;
	/** Hermes's label ("Allow once", "Allow for session", …). */
	label: string;
	kind: "allow" | "deny";
}

/** Where the shell is with Hermes. The bar shows anything but "ready". */
export type HermesState =
	/** No `hermes-acp` on PATH or in %LOCALAPPDATA%\hermes\bin. `installUrl` opens Nous's instructions. */
	| { state: "missing"; installUrl: string }
	/** `hermes-acp` is starting. `firstRun`: the Hermes home is new, which takes minutes. */
	| { state: "starting"; firstRun: boolean }
	| { state: "ready"; version: string }
	/** It exited or failed to start; the shell retries with backoff. */
	| { state: "failed"; message: string; retryInMs: number | null };

// ───────────────────────────── UI → shell ─────────────────────────────

export type Command =
	/**
	 * A message from the bar. While a reply runs, the shell steers it instead (ACP `/steer`),
	 * and the Result data is { steered: true }; otherwise { steered: false } once Hermes took it.
	 * `id` is echoed on every Event of this reply.
	 */
	| { type: "prompt"; id: string; text: string; now?: NowLine; images?: ImageAttachment[] }
	/** Stop the running reply or action (ACP session/cancel). */
	| { type: "cancel" }
	/** Start a new thread (a new Hermes session). Emits thread_changed. */
	| { type: "clear" }
	/** Set the thread's reasoning effort (ACP config option "reasoning_effort"). */
	| { type: "set_thinking"; level: ThinkingLevel }
	/** Result data: TranscriptItem[] for the current thread. */
	| { type: "transcript" }
	/** Result data: HistoryEntry[], newest first. `query` filters titles. */
	| { type: "history_list"; query?: string }
	/** Result data: TranscriptItem[] of that Hermes session (loaded read-only). */
	| { type: "history_read"; sessionId: string }
	/** Make that session the current thread (ACP session/resume). Emits thread_changed. */
	| { type: "history_restore"; sessionId: string }
	/**
	 * Run an action on a selection (SPEC §6). The shell sends this itself from an action hotkey.
	 *  - replace/show: a session of its own (or the thread with useThreadContext); streams
	 *    action_delta then action_end. replace pastes the result back (actions.rs).
	 *  - agent: a normal prompt in the thread, "<prompt>\n\nSelected text: …", with this id.
	 */
	| { type: "run_action"; id: string; action: ActionSpec; text: string }
	/** Result data: { available: boolean } — whether the user's own Hermes home has provider credentials to copy. */
	| { type: "credentials_offer" }
	/** Copy config.yaml, .env and auth.json from the user's own Hermes home (messaging settings left out), then restart Hermes. */
	| { type: "credentials_copy" }
	/** Start Hermes again now (after `failed`). */
	| { type: "restart" };

/** The answer to a `permission` Event. `optionId` null = dismissed (Hermes treats it as not allowed). */
export interface Answer {
	requestId: string;
	optionId: string | null;
}

// ───────────────────────────── shell → UI ─────────────────────────────

export type Event =
	| ({ type: "status" } & HermesState)
	/** Hermes's session settings changed: the thread's reasoning effort and the choices. */
	| { type: "thinking_changed"; level: ThinkingLevel; levels: ThinkingLevel[] }
	/** Waiting on the model (eyes: thinking). Also sent between tool calls. */
	| { type: "thinking"; id: string }
	| { type: "text_delta"; id: string; delta: string }
	/** Reasoning text (ACP agent_thought_chunk): only for the bar's faint thinking preview. */
	| { type: "thinking_delta"; id: string; delta: string }
	| { type: "tool_start"; id: string; toolCallId: string; name: string; summary: string }
	| { type: "tool_end"; id: string; toolCallId: string; ok: boolean; summary: string }
	| { type: "reply_end"; id: string; text: string; aborted: boolean }
	/** ACP usage_update. */
	| { type: "context"; tokens: number; contextWindow: number; percent: number }
	/** Current thread was replaced. The UI reloads the transcript. */
	| { type: "thread_changed"; reason: "clear" | "restore" | "resume"; sessionId: string; title: string | null }
	/** Hermes retitled the thread (ACP session_info_update). */
	| { type: "title"; sessionId: string; title: string }
	| { type: "action_delta"; id: string; delta: string }
	| { type: "action_end"; id: string; text: string; output: "replace" | "show"; aborted: boolean }
	/** Hermes asks before running something (ACP session/request_permission); answer with hermes_answer. */
	| { type: "permission"; requestId: string; id?: string; title: string; detail?: string; options: PermissionOption[] }
	/** The prompt was answered elsewhere or the turn ended: drop it from the bar. */
	| { type: "permission_closed"; requestId: string }
	| { type: "error"; id?: string; errorKind: ErrorKind; message: string }
	/** A one-line notice ("Remembered: …"); also a transcript row. */
	| { type: "notice"; text: string; at: number };
