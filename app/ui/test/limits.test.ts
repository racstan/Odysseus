import { describe, expect, test } from "bun:test";
import { HERMES_LIMITS } from "../src/lib/limits.ts";

describe("Hermes limits", () => {
	test("the list names the limits, voice and the dropped Winku features", () => {
		const text = HERMES_LIMITS.map((l) => `${l.title} ${l.detail}`).join("\n");
		for (const word of ["model", "thinking", "Voice", "Visuals"]) expect(text).toContain(word);
		// Stop works on every reply now, a reply taken back after a reconnect included.
		expect(text).not.toContain("reconnect");
	});
});
