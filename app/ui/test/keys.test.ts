import { expect, test } from "bun:test";
import { odysseusKey, type KeyPress } from "../src/main/keys.ts";

const key = (k: string, mods: Partial<KeyPress> = {}): KeyPress => ({ key: k, ctrl: false, alt: false, shift: false, meta: false, ...mods });

test("Esc and Ctrl+J are Odysseus' keys; other keys are not", () => {
	expect(odysseusKey(key("Escape"))).toBe("escape");
	expect(odysseusKey(key("j", { ctrl: true }))).toBe("transcript");
	expect(odysseusKey(key("J", { ctrl: true }))).toBe("transcript");
	expect(odysseusKey(key("j"))).toBeNull();
	expect(odysseusKey(key("j", { ctrl: true, shift: true }))).toBeNull();
	expect(odysseusKey(key("j", { ctrl: true, alt: true }))).toBeNull();
	expect(odysseusKey(key("Enter"))).toBeNull();
});
