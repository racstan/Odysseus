import { expect, test } from "bun:test";
import { toolVerb } from "../src/main/tools.ts";

test("a computer-use step reads as using the computer", () => {
	expect(toolVerb("computer_use", null)).toBe("Using the computer");
	expect(toolVerb("computer_use", null, true)).toBe("Wants to use the computer");
	expect(toolVerb("computer_use", true)).toBe("Used the computer");
	expect(toolVerb("computer_use", false)).toBe("Computer step failed");
});

test("other tools keep their name in the verb", () => {
	expect(toolVerb("terminal", null)).toBe("Running terminal");
	expect(toolVerb("terminal", null, true)).toBe("Wants to run terminal");
	expect(toolVerb("terminal", true)).toBe("Ran terminal");
	expect(toolVerb("terminal", false)).toBe("Failed terminal");
});
