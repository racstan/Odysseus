// Default settings for the browser mock and "Reset to default" in Settings. The shell
// (settings.rs) owns the real defaults; a Rust test checks the default actions match.
import { DEFAULT_THEME, defaultAppearance } from "./appearance.ts";
import type { Settings } from "./settings.ts";

export function defaultSettings(): Settings {
	return {
		version: 1,
		actions: [
			{
				name: "Rewrite",
				prompt:
					"Rewrite the selected text so it reads clearly and naturally. Keep the meaning, language and roughly the same length. Reply with the rewritten text only.",
				output: "replace",
				useThreadContext: false,
			},
			{
				name: "Fix grammar",
				prompt: "Fix spelling, grammar and punctuation in the selected text. Change nothing else. Reply with the corrected text only.",
				output: "replace",
				useThreadContext: false,
			},
			{
				name: "Shorter",
				prompt: "Make the selected text noticeably shorter without losing anything important. Keep the tone. Reply with the shortened text only.",
				output: "replace",
				useThreadContext: false,
			},
			{
				name: "Explain",
				prompt: "Explain the selected text in plain words. Be brief; use a short list only if it helps.",
				output: "show",
				useThreadContext: false,
			},
			{
				name: "Do it",
				prompt: "The selected text is a task or instruction. Carry it out with your tools, then say briefly what you did.",
				output: "agent",
				useThreadContext: true,
			},
		],
		hotkeys: {
			summon: "Ctrl+Alt+Space",
			actions: ["Ctrl+Alt+1", "Ctrl+Alt+2", "Ctrl+Alt+3", "Ctrl+Alt+4", "Ctrl+Alt+5"],
			askSelection: "Ctrl+Alt+Q",
			screenshot: "Ctrl+Alt+S",
			clear: "Ctrl+Alt+X",
			cycleThinking: "Ctrl+Alt+T",
			bring: "Ctrl+Alt+B",
		},
		// Winku uses plain Ctrl+Alt; Odysseus adds Shift so both can run side by side.
		leaderKey: "Ctrl+Alt+Shift",
		eyes: { hidden: false, size: "small", positions: {}, theme: DEFAULT_THEME, eyeColour: "level", customColour: "#5EF6F0", autoCollapse: true, collapseSeconds: 30 },
		appearance: defaultAppearance(),
		lookVersion: 2,
		updates: "auto",
		launchAtLogin: true,
		newChatOnLaunch: false,
	};
}
