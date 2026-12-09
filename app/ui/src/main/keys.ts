// What a key press does in Achilles wherever focus is in the main window.

export interface KeyPress {
	key: string;
	ctrl: boolean;
	alt: boolean;
	shift: boolean;
	meta: boolean;
}

export type AchillesKey = "escape" | "transcript";

export function achillesKey(press: KeyPress): AchillesKey | null {
	if (press.key === "Escape") return "escape";
	if (press.key.toLowerCase() === "j" && press.ctrl && !press.alt && !press.shift) return "transcript";
	return null;
}
