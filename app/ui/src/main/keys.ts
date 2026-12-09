// What a key press does in Odysseus wherever focus is in the main window.

export interface KeyPress {
	key: string;
	ctrl: boolean;
	alt: boolean;
	shift: boolean;
	meta: boolean;
}

export type OdysseusKey = "escape" | "transcript";

export function odysseusKey(press: KeyPress): OdysseusKey | null {
	if (press.key === "Escape") return "escape";
	if (press.key.toLowerCase() === "j" && press.ctrl && !press.alt && !press.shift) return "transcript";
	return null;
}
