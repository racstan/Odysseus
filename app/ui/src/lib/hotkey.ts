// Turning a keydown into a binding string like "Ctrl+Alt+Space" (the format settings.json uses).

const NAMED: Record<string, string> = {
	" ": "Space",
	Spacebar: "Space",
	ArrowUp: "Up",
	ArrowDown: "Down",
	ArrowLeft: "Left",
	ArrowRight: "Right",
	Escape: "Esc",
};

export function bindingFromEvent(event: KeyboardEvent): string | null {
	if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(event.key)) return null;
	let key = NAMED[event.key] ?? event.key;
	if (/^Key[A-Z]$/.test(event.code)) key = event.code.slice(3);
	else if (/^Digit[0-9]$/.test(event.code)) key = event.code.slice(5);
	else if (key.length === 1) key = key.toUpperCase();
	const parts = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift", event.metaKey && "Super", key];
	const binding = parts.filter(Boolean).join("+");
	// A global shortcut needs a modifier, except function keys like F13 (leader keys).
	if (!event.ctrlKey && !event.altKey && !event.metaKey && !/^F\d{1,2}$/.test(key)) return null;
	return binding;
}

/** Bindings used more than once. An empty binding means unbound, so it never clashes. */
export function duplicates(bindings: string[]): Set<string> {
	const seen = new Set<string>();
	const dupes = new Set<string>();
	for (const b of bindings.filter((b) => b.trim()).map((b) => b.toLowerCase())) {
		if (seen.has(b)) dupes.add(b);
		seen.add(b);
	}
	return dupes;
}

const MODIFIERS = new Set(["ctrl", "control", "alt", "option", "shift", "super", "win", "meta", "cmd", "command"]);
const parts = (binding: string) => binding.split("+").map((t) => t.trim()).filter(Boolean);
const isCtrl = (t: string) => ["ctrl", "control"].includes(t.toLowerCase());
const isAlt = (t: string) => ["alt", "option"].includes(t.toLowerCase());

/** The keys a binding really takes once the leader key is applied, as the shell registers them
 *  (hotkeys.rs `resolve`): the leader replaces Ctrl+Alt. A leader of modifiers joins with "+";
 *  an ordinary key (F13) is held first, written "F13, then 1". */
export function effectiveBinding(binding: string, leader: string | null | undefined): string {
	const keys = parts(binding);
	const lead = leader?.trim();
	if (!lead || !keys.some(isCtrl) || !keys.some(isAlt)) return binding;
	const rest = keys.filter((t) => !isCtrl(t) && !isAlt(t)).join("+");
	return parts(lead).every((t) => MODIFIERS.has(t.toLowerCase())) ? `${lead}+${rest}` : `${lead}, then ${rest}`;
}

/** A binding pressed in Settings, as stored: pressing the leader's modifiers with a key stores
 *  Ctrl+Alt+key, so the leader still applies to it (and changing the leader moves it too). */
export function storedBinding(pressed: string, leader: string | null | undefined): string {
	const lead = parts(leader?.trim() ?? "");
	if (lead.length === 0 || !lead.every((t) => MODIFIERS.has(t.toLowerCase()))) return pressed;
	const keys = parts(pressed);
	const mods = keys.filter((t) => MODIFIERS.has(t.toLowerCase())).map((t) => t.toLowerCase());
	const rest = keys.filter((t) => !MODIFIERS.has(t.toLowerCase()));
	const want = lead.map((t) => t.toLowerCase());
	const same = mods.length === want.length && want.every((m) => mods.includes(m));
	return same && rest.length > 0 ? ["Ctrl", "Alt", ...rest].join("+") : pressed;
}
