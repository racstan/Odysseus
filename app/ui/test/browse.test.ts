import { expect, test } from "bun:test";
import { atEnd, browseDistance, browseKey, EndGuard, GESTURE_GAP_MS } from "../src/main/browse.ts";

const press = (key: string, mods: Partial<{ ctrl: boolean; alt: boolean; shift: boolean; meta: boolean }> = {}) => ({
	key,
	ctrl: false,
	alt: false,
	shift: false,
	meta: false,
	...mods,
});

test("Up, Down, PageUp and PageDown in an empty message box step through the thread", () => {
	expect(browseKey(press("ArrowUp"), "")).toEqual({ dir: -1, page: false });
	expect(browseKey(press("ArrowDown"), "")).toEqual({ dir: 1, page: false });
	expect(browseKey(press("PageUp"), "")).toEqual({ dir: -1, page: true });
	expect(browseKey(press("PageDown"), "")).toEqual({ dir: 1, page: true });
});

test("the keys stay the message box's while it has text, with a modifier, or for other keys", () => {
	expect(browseKey(press("ArrowUp"), "hi")).toBeNull();
	expect(browseKey(press("PageUp"), " ")).toBeNull();
	expect(browseKey(press("ArrowUp", { shift: true }), "")).toBeNull();
	expect(browseKey(press("PageUp", { ctrl: true }), "")).toBeNull();
	expect(browseKey(press("Enter"), "")).toBeNull();
	expect(browseKey(press("ArrowLeft"), "")).toBeNull();
});

test("a line step is short, a page step is most of the list", () => {
	expect(browseDistance({ dir: -1, page: false }, 400)).toBe(-40);
	expect(browseDistance({ dir: 1, page: true }, 400)).toBe(340);
	expect(browseDistance({ dir: -1, page: true }, 10)).toBe(-40);
});

test("a list is at its end when scrolled to the newest message", () => {
	expect(atEnd({ scrollTop: 600, clientHeight: 400, scrollHeight: 1000 })).toBe(true);
	expect(atEnd({ scrollTop: 599, clientHeight: 400, scrollHeight: 1000 })).toBe(true);
	expect(atEnd({ scrollTop: 500, clientHeight: 400, scrollHeight: 1000 })).toBe(false);
	expect(atEnd({ scrollTop: 0, clientHeight: 400, scrollHeight: 300 })).toBe(true);
});

test("a key press down at the end closes; up or before the end does not", () => {
	const guard = new EndGuard();
	expect(guard.step(true, true, 0, false)).toBe(true);
	expect(guard.step(false, true, 0, false)).toBe(false);
	expect(guard.step(true, false, 0, false)).toBe(false);
});

test("a wheel gesture closes only if it began at the end", () => {
	const guard = new EndGuard();
	// A flick that coasts into the end does not close...
	expect(guard.step(true, false, 0, true)).toBe(false);
	expect(guard.step(true, false, 50, true)).toBe(false);
	expect(guard.step(true, true, 100, true)).toBe(false);
	expect(guard.step(true, true, 150, true)).toBe(false);
	// ...the next gesture, starting at the end, does.
	expect(guard.step(true, true, 150 + GESTURE_GAP_MS + 1, true)).toBe(true);
	// Turning up at the end never closes.
	expect(guard.step(false, true, 2000, true)).toBe(false);
});
