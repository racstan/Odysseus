// Mirror of app/src-tauri/src/settings.rs. Keep the two in sync; docs/ARCHITECTURE.md has the schema.
import type { Appearance, EyeColourId, ThemeId } from "./appearance.ts";
import type { ActionSpec } from "./protocol.ts";

export type UpdateMode = "auto" | "notify" | "off";

export interface Hotkeys {
	summon: string;
	/** Slots 1–5. */
	actions: string[];
	askSelection: string;
	screenshot: string;
	clear: string;
	cycleThinking: string;
	bring: string;
}

export type EyeSize = "small" | "medium" | "large";

export interface Settings {
	version: 1;
	/** Slots 1–5, in order. */
	actions: ActionSpec[];
	hotkeys: Hotkeys;
	leaderKey: string | null;
	eyes: {
		hidden: boolean;
		size: EyeSize;
		positions: Record<string, { x: number; y: number }>;
		/** Face theme (SPEC §4): midnight is today's dark look. */
		theme: ThemeId;
		/** Resting eye colour: by thinking level, a fixed colour or `custom`. */
		eyeColour: EyeColourId;
		/** `#RRGGBB`, used when `eyeColour` is custom. */
		customColour: string;
		/** Fold the open bar to the pill after `collapseSeconds` with nothing happening (SPEC §3). */
		autoCollapse: boolean;
		/** 5–1800. */
		collapseSeconds: number;
	};
	/** Settings > Appearance (SPEC §4): hair, mustache, beard, lashes and brows with their colours. */
	appearance: Appearance;
	/** Which default look the file has been through (settings.rs `LOOK_VERSION`); the shell sets it. */
	lookVersion?: number;
	updates: UpdateMode;
	launchAtLogin: boolean;
	/** Each launch starts a new chat instead of resuming the last one. */
	newChatOnLaunch: boolean;
}
