import { describe, expect, test } from "bun:test";
import { canStop, HERMES_LIMITS } from "../src/lib/limits.ts";

describe("Hermes limits", () => {
	test("Stop works on a running reply, but not on one taken back after a reconnect", () => {
		expect(canStop(false, null)).toBe(false);
		expect(canStop(true, null)).toBe(true);
		expect(canStop(true, { resumed: false })).toBe(true);
		expect(canStop(true, { resumed: true, done: false })).toBe(false);
		// Once it ended, a new turn may start under the same reply: Stop works again.
		expect(canStop(true, { resumed: true, done: true })).toBe(true);
	});
	test("the list names the three limits, voice and the dropped Winku features", () => {
		const text = HERMES_LIMITS.map((l) => `${l.title} ${l.detail}`).join("\n");
		for (const word of ["reconnect", "model", "thinking", "Voice", "Visuals"]) expect(text).toContain(word);
	});
});
