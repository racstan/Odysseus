import { expect, test } from "bun:test";
import { browseDistance, browseKey } from "../src/main/browse.ts";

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
