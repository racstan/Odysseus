import { expect, test } from "bun:test";
import { achillesKey, type KeyPress } from "../src/main/keys.ts";

const key = (k: string, mods: Partial<KeyPress> = {}): KeyPress => ({ key: k, ctrl: false, alt: false, shift: false, meta: false, ...mods });

test("Esc and Ctrl+J are Achilles' keys; other keys are not", () => {
	expect(achillesKey(key("Escape"))).toBe("escape");
	expect(achillesKey(key("j", { ctrl: true }))).toBe("transcript");
	expect(achillesKey(key("J", { ctrl: true }))).toBe("transcript");
	expect(achillesKey(key("j"))).toBeNull();
	expect(achillesKey(key("j", { ctrl: true, shift: true }))).toBeNull();
	expect(achillesKey(key("j", { ctrl: true, alt: true }))).toBeNull();
	expect(achillesKey(key("Enter"))).toBeNull();
});
