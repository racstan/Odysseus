// Typed wrappers for the shell's commands and events. See docs/ARCHITECTURE.md, "Shell ↔ UI contract".
// Outside Tauri (plain `vite` in a browser, used for UI work and screenshots) a mock shell is used.
import type { Answer, Command, Event as HermesEvent, HermesState, ImageAttachment, NowLine } from "./protocol.ts";
import type { Settings } from "./settings.ts";

export type WindowMode = "pill" | "bar" | "transcript";

export type MenuItem = "settings" | "history" | "hide_eyes" | "quit";

export type UiEvent =
	/** From the summon key: what was selected in the app, read before the bar took focus. */
	| { kind: "summon"; selection?: string | null }
	| { kind: "hide" }
	| { kind: "toggle_transcript" }
	| { kind: "ask_selection"; text: string }
	| { kind: "attach_screenshot"; image: ImageAttachment }
	| { kind: "clear" }
	| { kind: "cycle_thinking" }
	/** An action hotkey captured a selection and sent run_action with this id. */
	| { kind: "action_started"; id: string; slot: number; name: string; output: "replace" | "show" | "agent" }
	/** An action hotkey couldn't run: nothing selected, or the paste-back failed. */
	| { kind: "action_error"; id?: string; slot: number; name: string; message: string }
	| { kind: "menu"; item: MenuItem }
	/** An update is downloaded (auto) or available (notify): the eyes show a small dot. */
	| { kind: "update_ready"; version: string }
	/** "Bring Odysseus here": the pill starts gliding to the pointer (how far, logical px), or has arrived. */
	| { kind: "bring"; phase: "start"; dx: number; dy: number }
	| { kind: "bring"; phase: "end" }
	/** The pill moved across the screen: things now grow the other way. */
	| ({ kind: "layout" } & Layout)
	/** The hotkey prefix has been held alone (true), or that hold ended (false). */
	| { kind: "hotkey_hint"; show: boolean }
	/** A fullscreen app took focus (true) or gave it back (false); the pill is hidden meanwhile. */
	| { kind: "fullscreen"; active: boolean }
	/** The pill is being dragged with the mouse (true), or was dropped (false). */
	| { kind: "held"; active: boolean }
	/** Settings window: show this section (open_window with a section, while already open). */
	| { kind: "settings_section"; section: SettingsSection }
	/** Files are being dragged over the main window (true), or left or landed (false). */
	| { kind: "drag"; over: boolean }
	/** Files landed on the main window: the first picture, read as it is on disk, and every other path. */
	| { kind: "drop"; image: DroppedImage | null; paths: string[] }
	/** While `gazeFollow(true)`: the pointer moved, logical px from the main window's top-left. */
	| { kind: "gaze"; x: number; y: number };

/** A picture dropped on Odysseus, before it is scaled for the model (dropimage.ts). */
export interface DroppedImage {
	path: string;
	name: string;
	mimeType: string;
	/** base64 of the file, no data: prefix */
	data: string;
}

/** Settings sections that can be opened directly. */
export type SettingsSection = "actions" | "keys" | "appearance" | "model" | "tasks" | "addons" | "hermes" | "app";

/** Which way the bar and bubble grow from the pill: toward the middle of its monitor. */
export interface Layout {
	alignRight: boolean;
	above: boolean;
	/** The strip on the pill's far side (STRIP in stage.ts) is on screen. Older shells leave it
	 * out: treat that as room. */
	room?: boolean;
}

/** A shape the main window draws, logical px from the stage's top-left. */
export interface Shape {
	x: number;
	y: number;
	w: number;
	h: number;
	/** Corner radius, logical px. The window region is rounded to match on Windows. */
	r: number;
}

type Unlisten = () => void;

/** Commands that answer with data: every one but the two that carry a reply id. */
export type CallMessage = Exclude<Command, { type: "prompt" | "run_action" }>;

export interface ShellImpl {
	invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
	listen<T>(event: string, handler: (payload: T) => void): Promise<Unlisten>;
}

/** Running inside the app, not the browser preview with its mock engine (ui/src/lib/mock.ts). */
export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const impl: Promise<ShellImpl> = isTauri
	? Promise.all([import("@tauri-apps/api/core"), import("@tauri-apps/api/event")]).then(([core, event]) => ({
			invoke: <T>(command: string, args?: Record<string, unknown>) => core.invoke<T>(command, args),
			listen: <T>(name: string, handler: (payload: T) => void) => event.listen<T>(name, ({ payload }) => handler(payload)),
		}))
	: import("./mock.ts").then((m) => m.createMockShell());

async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
	return (await impl).invoke<T>(command, args);
}

async function listen<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
	return (await impl).listen<T>(event, handler);
}

export interface HotkeyFailure {
	/** Settings field: "summon", "action1"…"action5", "askSelection", "screenshot", "clear", "cycleThinking", "bring" or "leaderKey". */
	name: string;
	binding: string;
	error: string;
}

export interface HotkeysStatus {
	failed: HotkeyFailure[];
}

export interface AltGrReport {
	/** null when the platform can't tell (not Windows), false on X11, where AltGr is a key of its own. */
	altGr: boolean | null;
	/** Keys that type a character with Ctrl+Alt in the current layout. */
	keys: string[];
	/** Settings fields of bindings that use Ctrl+Alt with one of those keys. */
	conflicts: string[];
	/** What to offer instead, "Ctrl+Shift". */
	suggestion: string;
}

export interface UpdateStatus {
	state: "idle" | "checking" | "available" | "downloading" | "ready" | "error";
	version?: string;
	notes?: string;
	error?: string;
}

export const shell = {
	/** Fire and forget: a Command to the Hermes bridge. */
	send: (message: Command) => invoke<void>("hermes_send", { message }),
	/** A Command that answers with data (transcript, history_list, history_read, credentials_offer…). */
	call: <T>(message: CallMessage) => invoke<T>("hermes_call", { message }),
	/** The answer to a `permission` Event. */
	answer: (answer: Answer) => invoke<void>("hermes_answer", { answer }),
	/** The last status the shell reported, for a window that opened after it. */
	hermesStatus: () => invoke<HermesState | null>("hermes_status"),
	/** Odysseus' own Hermes home, a path. */
	hermesHome: () => invoke<string>("hermes_home"),
	openHermesHome: () => invoke<void>("hermes_open_home"),
	settingsGet: () => invoke<Settings>("settings_get"),
	/** Tell the shell whether the eyes are awake; it reads the caret only then. */
	eyesAwake: (awake: boolean) => (isTauri ? invoke<void>("eyes_awake", { awake }) : Promise.resolve()),
	settingsSet: (settings: Settings) => invoke<Settings>("settings_set", { settings }),
	/** One Settings page ("actions", "keys", "appearance", "app") or "all" back at its defaults; resolves to the new settings. */
	settingsReset: (scope: string) => invoke<Settings>("settings_reset", { scope }),
	/** Forgets the saved pill positions and moves the pill to its fresh-install spot. */
	pillResetPosition: () => invoke<Settings>("pill_reset_position"),
	windowMode: (mode: WindowMode) => invoke<void>("window_mode", { mode }),
	/** The stage size and the shapes drawn on it (logical px). The window becomes the stage around
	 * the pill, clipped to the shapes on Windows. Returns which way things grow. */
	/** `inset`: the strip on the pill's far side; `side`: room past the pill's outer side (long hair). */
	windowShape: (width: number, height: number, inset: number, side: number, shapes: Shape[]) => invoke<Layout>("window_shape", { width, height, inset, side, shapes }),
	windowLayout: () => invoke<Layout | null>("window_layout"),
	openWindow: (name: "settings" | "history", section?: SettingsSection) =>
		invoke<void>("open_window", section ? { name, section } : { name }),
	/** Report the pointer (`ui` `gaze`) while true, so the eyes can follow it across the screen. */
	gazeFollow: (on: boolean) => invoke<void>("gaze_follow", { on }),
	contextMenu: () => invoke<void>("context_menu"),
	hotkeysStatus: () => invoke<HotkeysStatus>("hotkeys_status"),
	hotkeysAltGr: () => invoke<AltGrReport>("hotkeys_altgr"),
	nowLine: () => invoke<NowLine>("now_line"),
	screenshot: () => invoke<ImageAttachment>("screenshot"),
	/** Open an http(s) URL in the default browser. */
	openExternal: (url: string) => invoke<void>("open_external", { url }),
	updateStatus: () => invoke<UpdateStatus>("update_status"),
	updateCheck: () => invoke<UpdateStatus>("update_check"),
	/** Download if needed, install and relaunch. */
	updateRestart: () => invoke<void>("update_restart"),
	appVersion: async () => {
		if (!isTauri) return "0.0.1";
		const { getVersion } = await import("@tauri-apps/api/app");
		return getVersion();
	},
	/** Drag the main window by the eyes until the button comes up. The shell follows the mouse
	 * itself; touch and pen use the OS move (core:window:allow-start-dragging). */
	startDrag: async (pointerType: string) => {
		if (!isTauri) return;
		if (pointerType === "mouse") return invoke<void>("window_drag");
		const { getCurrentWindow } = await import("@tauri-apps/api/window");
		await getCurrentWindow().startDragging();
	},
	/** Close the current window (Settings, History). */
	closeWindow: async () => {
		if (!isTauri) return window.close();
		const { getCurrentWindow } = await import("@tauri-apps/api/window");
		await getCurrentWindow().close();
	},
};

export const onHermes = (handler: (event: HermesEvent) => void) => listen<HermesEvent>("hermes", handler);
/** A Hermes setting or add-on changed (by any window, or by the shell's own migration). */
export const onHermesChanged = (handler: () => void) =>
	listen<HermesEvent>("hermes", (event) => {
		if (event.type === "settings_changed") handler();
	});
export const onUi = (handler: (event: UiEvent) => void) => listen<UiEvent>("ui", handler);
/** The text caret of the app being typed in, in logical px from the main window's top-left (Lively eyes). */
/** Lively: the pointer came near the pill (the shell polls while the eyes sleep): wake the eyes. */
export const onPointerNear = (handler: () => void) => listen<null>("pointer-near", () => handler());
export const onCaret = (handler: (at: { x: number; y: number }) => void) => listen<{ x: number; y: number }>("caret", handler);

export const onSettingsChanged = (handler: (settings: Settings) => void) => listen<Settings>("settings_changed", handler);

export const onUpdateStatus = (handler: (status: UpdateStatus) => void) => listen<UpdateStatus>("update_status", handler);

export const onHotkeysStatus = (handler: (status: HotkeysStatus) => void) => listen<HotkeysStatus>("hotkeys_status", handler);

let nextId = 0;
/** Unique id for prompts and actions sent from this window. */
export function newId(prefix: string): string {
	nextId += 1;
	return `${prefix}-${Date.now().toString(36)}-${nextId}`;
}
