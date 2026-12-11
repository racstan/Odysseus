import { describe, expect, test } from "bun:test";
import type { SlashCatalog } from "../src/lib/protocol.ts";
import {
	applySlashCompletion,
	detectSlashTrigger,
	findRetiredNotice,
	formatSlashHelp,
	isLeadingSlash,
	mergeSlashCatalog,
	parseCommandInvocation,
	resolveSettingsSection,
} from "../src/main/slash.ts";

const SAMPLE_CATALOG: SlashCatalog = {
	commands: [
		{ name: "/new", description: "Start a new thread", aliases: ["/clear", "/reset"], subcommands: [], kind: "command" },
		{ name: "/help", description: "Hermes help", aliases: [], subcommands: [], kind: "command" },
		{ name: "/status", description: "Show Hermes session status", aliases: [], subcommands: [], kind: "command" },
		{ name: "/compress", description: "Compress conversation context", aliases: ["/compact"], subcommands: ["here", "--preview"], kind: "command", argumentMode: "mixed" },
		{ name: "/skills", description: "Inspect, approve, or manage skills", aliases: [], subcommands: ["pending", "approve", "reject"], allowedSubcommands: ["pending", "approve", "reject"], kind: "command", argumentMode: "options" },
		{ name: "/steer", description: "Steer a running reply", aliases: ["/s"], subcommands: [], kind: "command" },
		{ name: "/queue", description: "Queue next turn", aliases: ["/q"], subcommands: [], kind: "command" },
		{ name: "/notes:sync", description: "Sync project notes", aliases: [], subcommands: [], kind: "plugin" },
		{ name: "/standup", description: "Summarize daily standup items", aliases: [], subcommands: ["team", "solo"], kind: "user" },
		{ name: "/pdf", description: "Read and fill PDF forms", aliases: [], subcommands: [], kind: "skill", usage: 0, origin: "bundled" },
		{ name: "/github-pr", description: "Review a GitHub pull request", aliases: [], subcommands: [], kind: "skill", usage: 4, origin: "user" },
		{ name: "/custom-brief", description: "Draft an executive brief", aliases: [], subcommands: [], kind: "skill", usage: 0, origin: "user" },
	],
	retired: {
		"/paste": "Paste images directly into the bar instead.",
	},
};

describe("mergeSlashCatalog", () => {
	test("shadows overlapping Hermes commands with Odysseus local definitions", () => {
		const defs = mergeSlashCatalog(SAMPLE_CATALOG, ["none", "low", "high"]);
		const names = defs.map((d) => d.name);
		expect(names.filter((n) => n === "/clear")).toHaveLength(1);
		expect(names.filter((n) => n === "/new")).toHaveLength(0);
		expect(names.filter((n) => n === "/help")).toHaveLength(1);
		expect(defs.find((d) => d.name === "/clear")?.source).toBe("local");
		expect(defs.find((d) => d.name === "/thinking")?.subcommands).toEqual(["none", "low", "high"]);
		expect(names).toContain("/status");
		expect(names).toContain("/github-pr");
		expect(names).not.toContain("/steer");
		expect(names).not.toContain("/queue");
	});
});

describe("detectSlashTrigger and ranking", () => {
	const defs = mergeSlashCatalog(SAMPLE_CATALOG, ["none", "low", "medium", "high"]);

	test("browsing with bare `/` hides unused bundled skills but keeps user and used skills", () => {
		const trigger = detectSlashTrigger("/", 1, defs);
		expect(trigger).not.toBeNull();
		expect(trigger?.stage).toBe("command");
		const labels = trigger!.candidates.map((c) => c.label);
		expect(labels).toContain("/clear");
		expect(labels).toContain("/status");
		expect(labels).toContain("/github-pr");
		expect(labels).toContain("/custom-brief");
		expect(labels).not.toContain("/pdf");
	});

	test("typing after `/` reveals bundled skills and ranks exact/alias/prefix/subsequence/description", () => {
		const pdf = detectSlashTrigger("/pdf", 4, defs);
		expect(pdf?.candidates[0]?.label).toBe("/pdf");

		const byAlias = detectSlashTrigger("/new", 4, defs);
		expect(byAlias?.candidates[0]?.label).toBe("/clear");
		expect(byAlias?.candidates[0]?.matchedAlias).toBe("/new");

		const byCompactAlias = detectSlashTrigger("/compac", 7, defs);
		expect(byCompactAlias?.candidates[0]?.label).toBe("/compress");
		expect(byCompactAlias?.candidates[0]?.matchedAlias).toBe("/compact");

		const subsequence = detectSlashTrigger("/stts", 5, defs);
		expect(subsequence?.candidates.some((c) => c.label === "/status")).toBe(true);

		const byDesc = detectSlashTrigger("/reasoning", 10, defs);
		expect(byDesc?.candidates[0]?.label).toBe("/thinking");
	});

	test("ignores file paths and standalone slashes", () => {
		expect(isLeadingSlash("/etc/hosts")).toBe(false);
		expect(detectSlashTrigger("/etc/hosts", 10, defs)).toBeNull();
		expect(detectSlashTrigger("/  foo", 6, defs)).toBeNull();
		expect(detectSlashTrigger("hello\n/clear", 12, defs)).toBeNull();
	});

	test("a bare command runs on Enter unless Hermes needs one of its options", () => {
		expect(detectSlashTrigger("/compress ", 10, defs)?.bareRuns).toBe(true);
		expect(detectSlashTrigger("/thinking ", 10, defs)?.bareRuns).toBe(true);
		expect(detectSlashTrigger("/compress h", 11, defs)?.bareRuns).toBe(false);
		expect(detectSlashTrigger("/skills ", 8, defs)?.bareRuns).toBe(false);
	});

	test("offers and filters subcommands then closes after argument space", () => {
		const allThinking = detectSlashTrigger("/thinking ", 10, defs);
		expect(allThinking?.stage).toBe("subcommand");
		expect(allThinking?.candidates.map((c) => c.label)).toEqual(["none", "low", "medium", "high"]);

		const filteredThinking = detectSlashTrigger("/thinking hi", 12, defs);
		expect(filteredThinking?.candidates.map((c) => c.label)).toEqual(["high"]);
		expect(filteredThinking?.candidates[0]?.submitOnEnter).toBe(true);

		const settingsSec = detectSlashTrigger("/settings app", 13, defs);
		expect(settingsSec?.candidates.map((c) => c.label)).toEqual(["app", "appearance"]);

		const skillsSub = detectSlashTrigger("/skills p", 9, defs);
		expect(skillsSub?.candidates.map((c) => c.label)).toEqual(["pending", "approve"]);

		const skillsSubNarrow = detectSlashTrigger("/skills pe", 10, defs);
		expect(skillsSubNarrow?.candidates.map((c) => c.label)).toEqual(["pending"]);

		// Second space moves into free-form argument zone so menu dismisses cleanly.
		expect(detectSlashTrigger("/skills approve ", 16, defs)).toBeNull();
	});

	test("completes inline /skills mid-message while skipping commands, math, and URLs", () => {
		const mid = detectSlashTrigger("Please review with /git", 23, defs);
		expect(mid?.stage).toBe("inline-skill");
		expect(mid?.candidates.map((c) => c.label)).toEqual(["/github-pr"]);

		// Commands like `/clear` or `/status` must not appear in inline skill lookup.
		expect(detectSlashTrigger("Try to /cle", 11, defs)).toBeNull();
		expect(detectSlashTrigger("10 / 2", 6, defs)).toBeNull();
		expect(detectSlashTrigger("and/or", 6, defs)).toBeNull();
		expect(detectSlashTrigger("Visit https://example.com/pdf", 29, defs)).toBeNull();
	});

	test("applySlashCompletion replaces the active token cleanly without clobbering trailing text", () => {
		const defs = mergeSlashCatalog(SAMPLE_CATALOG, ["low", "high"]);
		const trigger = detectSlashTrigger("Use /pdf to summarize", 8, defs)!;
		const applied = applySlashCompletion("Use /pdf to summarize", trigger, trigger.candidates[0]!);
		expect(applied.text).toBe("Use /pdf to summarize");
		expect(applied.cursor).toBe(9);

		const partial = detectSlashTrigger("Use /pd please", 7, defs)!;
		const fixed = applySlashCompletion("Use /pd please", partial, partial.candidates[0]!);
		expect(fixed.text).toBe("Use /pdf please");
		expect(fixed.cursor).toBe(9);
	});
});

describe("invocation parsing and helpers", () => {
	test("maps aliases to local command IDs and resolves settings aliases", () => {
		expect(parseCommandInvocation("/new")).toEqual({ command: "/new", args: "", localId: "clear" });
		expect(parseCommandInvocation("  /reset")).toEqual({ command: "/reset", args: "", localId: "clear" });
		expect(parseCommandInvocation("/settings shortcuts")).toEqual({ command: "/settings", args: "shortcuts", localId: "settings" });
		expect(resolveSettingsSection("shortcuts")).toBe("keys");
		expect(resolveSettingsSection("appearance")).toBe("appearance");
		expect(resolveSettingsSection("nonexistent")).toBeNull();
	});

	test("matches retired notices and formats slash help", () => {
		expect(findRetiredNotice("/paste image", SAMPLE_CATALOG)).toBe("Paste images directly into the bar instead.");
		expect(findRetiredNotice("/status", SAMPLE_CATALOG)).toBeNull();
		const help = formatSlashHelp(mergeSlashCatalog(SAMPLE_CATALOG, ["low", "high"]));
		expect(help).toContain("`/clear` (/new, /reset)");
		expect(help).toContain("`/status`");
		expect(help).toContain("Skills (3)");
	});
});
