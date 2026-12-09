import { expect, test } from "bun:test";
import { duplicates, effectiveBinding, storedBinding } from "../src/lib/hotkey.ts";

test("a binding used twice is a clash, in any case", () => {
	expect(duplicates(["Ctrl+Alt+B", "ctrl+alt+b", "Ctrl+Alt+Q"])).toEqual(new Set(["ctrl+alt+b"]));
});

test("cleared (empty) bindings never clash with each other", () => {
	expect(duplicates(["", "", " ", "Ctrl+Alt+Q"]).size).toBe(0);
});

test("the leader key replaces Ctrl+Alt in what Settings shows", () => {
	expect(effectiveBinding("Ctrl+Alt+1", "Ctrl+Alt+Shift")).toBe("Ctrl+Alt+Shift+1");
	expect(effectiveBinding("Ctrl+Alt+Space", null)).toBe("Ctrl+Alt+Space");
	expect(effectiveBinding("Ctrl+Shift+Q", "Ctrl+Alt+Shift")).toBe("Ctrl+Shift+Q");
	expect(effectiveBinding("Ctrl+Alt+T", "F13")).toBe("F13, then T");
	expect(effectiveBinding("", "Ctrl+Alt+Shift")).toBe("");
});

test("pressing the leader with a key stores it under Ctrl+Alt", () => {
	expect(storedBinding("Ctrl+Alt+Shift+1", "Ctrl+Alt+Shift")).toBe("Ctrl+Alt+1");
	expect(storedBinding("Ctrl+Shift+Q", "Ctrl+Alt+Shift")).toBe("Ctrl+Shift+Q");
	expect(storedBinding("Ctrl+Alt+Shift+1", null)).toBe("Ctrl+Alt+Shift+1");
	expect(storedBinding("Ctrl+Alt+Shift+1", "F13")).toBe("Ctrl+Alt+Shift+1");
});
