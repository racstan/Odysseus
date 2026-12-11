// Pure slash-command catalog merging, cursor trigger detection, ranking and completion for the bar.
import type { SlashArgumentMode, SlashCatalog, ThinkingLevel } from "../lib/protocol.ts";
import type { SettingsSection } from "../lib/shell.ts";

export type SlashSource = "local" | "command" | "skill" | "plugin" | "user" | "subcommand";

export type LocalCommandId =
	| "clear"
	| "stop"
	| "history"
	| "transcript"
	| "settings"
	| "thinking"
	| "screenshot"
	| "close"
	| "hide"
	| "help";

export interface SlashDefinition {
	name: string;
	description: string;
	aliases: string[];
	subcommands: string[];
	source: Exclude<SlashSource, "subcommand">;
	localId?: LocalCommandId;
	argumentMode?: SlashArgumentMode;
	usage?: number;
	origin?: string;
	busyAllowed: boolean;
	submitOnEnter: boolean;
}

export interface SlashCandidate {
	/** Stable key for list rendering and ARIA active-descendant ids. */
	id: string;
	/** Primary display text (e.g. "/clear" or "high"). */
	label: string;
	/** Text inserted into [replaceFrom, replaceTo]. */
	insertText: string;
	description: string;
	source: SlashSource;
	/** Aliases shown subtly when helpful or when matched via an alias. */
	aliases: string[];
	matchedAlias?: string;
	/** Whether selecting with Enter should run immediately (vs completing with a trailing space). */
	submitOnEnter: boolean;
	/** Whether the command offers subcommands (`Tab` adds a space to reveal them immediately). */
	hasSubcommands: boolean;
	/** Whether a candidate represents a local action available while Hermes is streaming. */
	busyAllowed: boolean;
}

export interface SlashTrigger {
	stage: "command" | "subcommand" | "inline-skill";
	/** Query string being matched (without leading `/` at command stage). */
	query: string;
	replaceFrom: number;
	replaceTo: number;
	candidates: SlashCandidate[];
	/**
	 * Subcommand stage with nothing typed after `/cmd `: Enter runs the bare command instead of
	 * picking the first subcommand (so `/compress` Enter Enter never becomes `/compress here`).
	 * False when Hermes only accepts the command with one of its options.
	 */
	bareRuns?: boolean;
}

export const SETTINGS_SECTIONS: readonly SettingsSection[] = [
	"actions",
	"keys",
	"appearance",
	"model",
	"tasks",
	"addons",
	"hermes",
	"app",
];

const SETTINGS_SECTION_ALIASES: Record<string, SettingsSection> = {
	action: "actions",
	shortcuts: "keys",
	shortcut: "keys",
	hotkeys: "keys",
	hotkey: "keys",
	key: "keys",
	theme: "appearance",
	eyes: "appearance",
	look: "appearance",
	providers: "model",
	provider: "model",
	models: "model",
	cron: "tasks",
	schedule: "tasks",
	plugins: "addons",
	plugin: "addons",
	skills: "addons",
	mcp: "addons",
	toolsets: "addons",
	general: "app",
	updates: "app",
};

const THINKING_FALLBACK_LEVELS: readonly string[] = ["off", "minimal", "low", "medium", "high", "xhigh"];

/** Hermes commands whose subcommands or arguments do NOT benefit from auto-submitting bare on Enter. */
const COMPLETE_ONLY_ON_ENTER = new Set(["/model", "/skills", "/goal", "/branch", "/title", "/personality"]);
const HIDDEN_HERMES_COMMANDS = new Set(["/queue", "/steer"]);

const MAX_RESULTS = 40;

export function buildLocalCommands(thinkingLevels: readonly ThinkingLevel[] = []): SlashDefinition[] {
	const levels = thinkingLevels.length > 0 ? [...thinkingLevels] : [...THINKING_FALLBACK_LEVELS];
	return [
		{
			name: "/clear",
			description: "Start a new thread",
			aliases: ["/new", "/reset"],
			subcommands: [],
			source: "local",
			localId: "clear",
			busyAllowed: true,
			submitOnEnter: true,
		},
		{
			name: "/stop",
			description: "Stop the running reply",
			aliases: ["/cancel"],
			subcommands: [],
			source: "local",
			localId: "stop",
			busyAllowed: true,
			submitOnEnter: true,
		},
		{
			name: "/history",
			description: "Open chat history",
			aliases: [],
			subcommands: [],
			source: "local",
			localId: "history",
			busyAllowed: true,
			submitOnEnter: true,
		},
		{
			name: "/transcript",
			description: "Toggle the thread transcript",
			aliases: [],
			subcommands: [],
			source: "local",
			localId: "transcript",
			busyAllowed: true,
			submitOnEnter: true,
		},
		{
			name: "/settings",
			description: "Open Settings (optional section)",
			aliases: ["/prefs"],
			subcommands: [...SETTINGS_SECTIONS],
			source: "local",
			localId: "settings",
			argumentMode: "options",
			busyAllowed: true,
			submitOnEnter: true,
		},
		{
			name: "/thinking",
			description: "Change reasoning effort for this thread",
			aliases: ["/reasoning"],
			subcommands: levels,
			source: "local",
			localId: "thinking",
			argumentMode: "options",
			busyAllowed: false,
			submitOnEnter: false,
		},
		{
			name: "/screenshot",
			description: "Capture a screenshot and attach it",
			aliases: ["/shot"],
			subcommands: [],
			source: "local",
			localId: "screenshot",
			busyAllowed: true,
			submitOnEnter: true,
		},
		{
			name: "/hide",
			description: "Hide Odysseus to the tray",
			aliases: [],
			subcommands: [],
			source: "local",
			localId: "hide",
			busyAllowed: true,
			submitOnEnter: true,
		},
		{
			name: "/close",
			description: "Fold the bar back to the eyes",
			aliases: [],
			subcommands: [],
			source: "local",
			localId: "close",
			busyAllowed: true,
			submitOnEnter: true,
		},
		{
			name: "/help",
			description: "Show available slash commands",
			aliases: ["/?"],
			subcommands: [],
			source: "local",
			localId: "help",
			busyAllowed: true,
			submitOnEnter: true,
		},
	];
}

function normalizeSlashName(raw: string): string {
	const trimmed = raw.trim().toLowerCase();
	return trimmed.startsWith("/") ? trimmed : `/${trimmed}`;
}

export function mergeSlashCatalog(
	catalog: SlashCatalog | null,
	thinkingLevels: readonly ThinkingLevel[] = [],
): SlashDefinition[] {
	const locals = buildLocalCommands(thinkingLevels);
	const taken = new Set<string>();
	for (const cmd of locals) {
		taken.add(cmd.name.toLowerCase());
		for (const alias of cmd.aliases) taken.add(alias.toLowerCase());
	}

	const merged: SlashDefinition[] = [...locals];
	if (!catalog) return merged;

	for (const entry of catalog.commands) {
		const normName = normalizeSlashName(entry.name);
		if (HIDDEN_HERMES_COMMANDS.has(normName)) {
			continue;
		}
		const normAliases = entry.aliases.map(normalizeSlashName);
		if (taken.has(normName) || normAliases.some((a) => taken.has(a))) {
			continue;
		}
		taken.add(normName);
		const isSkill = entry.kind === "skill";
		const hasSubcommands = entry.subcommands.length > 0;
		const busyAllowed = normName === "/steer" || normAliases.includes("/steer");
		const submitOnEnter = !isSkill && !hasSubcommands && !COMPLETE_ONLY_ON_ENTER.has(normName);

		merged.push({
			name: entry.name.startsWith("/") ? entry.name : `/${entry.name}`,
			description: entry.description,
			aliases: entry.aliases,
			subcommands: entry.subcommands,
			source: entry.kind,
			argumentMode: entry.argumentMode,
			usage: entry.usage,
			origin: entry.origin,
			busyAllowed,
			submitOnEnter,
		});
	}
	return merged;
}

/** Whether text begins with a standalone `/token` (never paths like `/etc/hosts`). */
export function isLeadingSlash(text: string): boolean {
	const stripped = text.trimStart();
	if (!stripped.startsWith("/")) return false;
	const token = stripped.slice(1).split(/\s/, 1)[0] ?? "";
	return token.length > 0 && !token.includes("/");
}

export interface ParsedSlashInvocation {
	/** Lowercased canonical or raw token with leading `/` (e.g. `"/clear"` or `"/status"`). */
	command: string;
	args: string;
	localId: LocalCommandId | null;
}

const LOCAL_MAP = new Map<string, LocalCommandId>();
for (const cmd of buildLocalCommands()) {
	if (!cmd.localId) continue;
	LOCAL_MAP.set(cmd.name.toLowerCase(), cmd.localId);
	for (const alias of cmd.aliases) LOCAL_MAP.set(alias.toLowerCase(), cmd.localId);
}

export function parseCommandInvocation(text: string): ParsedSlashInvocation | null {
	const stripped = text.trim();
	if (!isLeadingSlash(stripped)) return null;
	const match = /^(\/\S+)(?:\s+([\s\S]*))?$/.exec(stripped);
	if (!match) return null;
	const command = match[1].toLowerCase();
	const args = (match[2] ?? "").trim();
	return {
		command,
		args,
		localId: LOCAL_MAP.get(command) ?? null,
	};
}

export function isBusyAllowedHermesCommand(command: string): boolean {
	const lower = command.toLowerCase();
	return lower === "/steer" || lower === "/s";
}

export function resolveSettingsSection(arg: string): SettingsSection | null {
	const key = arg.trim().toLowerCase().split(/\s+/)[0] ?? "";
	if (!key) return null;
	if ((SETTINGS_SECTIONS as readonly string[]).includes(key)) {
		return key as SettingsSection;
	}
	return SETTINGS_SECTION_ALIASES[key] ?? null;
}

export function findRetiredNotice(text: string, catalog: SlashCatalog | null): string | null {
	if (!catalog) return null;
	const parsed = parseCommandInvocation(text);
	if (!parsed) return null;
	return catalog.retired[parsed.command] ?? null;
}

/**
 * Computes a rank tuple where lower numbers win:
 * 0 = exact name
 * 1 = exact alias
 * 2 = name starts with query
 * 3 = alias starts with query
 * 4 = word-boundary match in name or alias
 * 5 = contiguous substring in name or alias
 * 6 = ordered-character subsequence in name
 * 7 = word-prefix/substring match in description or subcommands
 * null = no match
 */
function scoreString(target: string, query: string): { tier: number; gap: number } | null {
	const lower = target.toLowerCase();
	if (lower === query) return { tier: 0, gap: 0 };
	if (lower.startsWith(query)) return { tier: 2, gap: lower.length - query.length };
	const idx = lower.indexOf(query);
	if (idx > 0) {
		const prev = lower[idx - 1];
		if (prev === "-" || prev === "_" || prev === ":") {
			return { tier: 4, gap: idx };
		}
		return { tier: 5, gap: idx };
	}
	// Ordered subsequence match (e.g. `clr` -> `clear`, `stts` -> `status`)
	if (query.length >= 2) {
		let qi = 0;
		let spanStart = -1;
		for (let i = 0; i < lower.length && qi < query.length; i++) {
			if (lower[i] === query[qi]) {
				if (spanStart < 0) spanStart = i;
				qi++;
			}
		}
		if (qi === query.length) {
			return { tier: 6, gap: lower.length - query.length + spanStart };
		}
	}
	return null;
}

interface ScoredEntry {
	def: SlashDefinition;
	tier: number;
	gap: number;
	matchedAlias?: string;
}

function scoreDefinition(def: SlashDefinition, rawQuery: string): ScoredEntry | null {
	const query = rawQuery.trim().toLowerCase().replace(/^\/+/, "");
	if (!query) {
		return { def, tier: 0, gap: 0 };
	}

	const bareName = def.name.slice(1);
	let best: ScoredEntry | null = null;
	const consider = (tier: number, gap: number, matchedAlias?: string) => {
		if (!best || tier < best.tier || (tier === best.tier && gap < best.gap)) {
			best = { def, tier, gap, matchedAlias };
		}
	};

	const nameScore = scoreString(bareName, query);
	if (nameScore) consider(nameScore.tier, nameScore.gap);

	for (const alias of def.aliases) {
		const aliasScore = scoreString(alias.slice(1), query);
		if (aliasScore) {
			// Map exact (0) -> 1, prefix (2) -> 3; keep other tiers intact.
			const aliasTier = aliasScore.tier === 0 ? 1 : aliasScore.tier === 2 ? 3 : aliasScore.tier;
			consider(aliasTier, aliasScore.gap, alias);
		}
	}

	const subHit = def.subcommands.find((s) => s.toLowerCase().includes(query));
	if (subHit) consider(7, subHit.length);

	const descLower = def.description.toLowerCase();
	const descIdx = descLower.indexOf(query);
	if (descIdx >= 0) {
		const atWordStart = descIdx === 0 || /\W/.test(descLower[descIdx - 1] ?? "");
		consider(7, (atWordStart ? 0 : 100) + descIdx);
	}

	return best;
}

function compareScored(a: ScoredEntry, b: ScoredEntry, browsing: boolean): number {
	if (a.tier !== b.tier) return a.tier - b.tier;
	if (a.gap !== b.gap) return a.gap - b.gap;
	if (browsing) {
		const sourceOrder = (s: SlashDefinition["source"]) =>
			s === "local" ? 0 : s === "command" ? 1 : s === "user" ? 2 : s === "plugin" ? 3 : 4;
		const sa = sourceOrder(a.def.source);
		const sb = sourceOrder(b.def.source);
		if (sa !== sb) return sa - sb;
	} else if (a.def.source === "local" && b.def.source !== "local") {
		return -1;
	} else if (b.def.source === "local" && a.def.source !== "local") {
		return 1;
	}
	const usageDiff = (b.def.usage ?? 0) - (a.def.usage ?? 0);
	if (usageDiff !== 0) return usageDiff;
	if (a.def.name.length !== b.def.name.length) return a.def.name.length - b.def.name.length;
	return a.def.name.localeCompare(b.def.name);
}

function toCommandCandidate(entry: ScoredEntry, stage: "command" | "inline-skill"): SlashCandidate {
	const { def } = entry;
	return {
		id: `${stage}:${def.name}`,
		label: def.name,
		insertText: stage === "inline-skill" ? `${def.name} ` : def.submitOnEnter ? def.name : `${def.name} `,
		description: def.description,
		source: def.source,
		aliases: def.aliases,
		matchedAlias: entry.matchedAlias,
		submitOnEnter: stage === "inline-skill" ? false : def.submitOnEnter,
		hasSubcommands: stage === "command" && def.subcommands.length > 0,
		busyAllowed: stage === "inline-skill" ? true : def.busyAllowed,
	};
}

function findCommandByToken(defs: readonly SlashDefinition[], tokenLower: string): SlashDefinition | undefined {
	return defs.find(
		(d) => d.name.toLowerCase() === tokenLower || d.aliases.some((a) => a.toLowerCase() === tokenLower),
	);
}

function tokenEndAt(text: string, cursor: number): number {
	let end = cursor;
	while (end < text.length && !/\s/.test(text[end])) end++;
	return end;
}

export function detectSlashTrigger(
	text: string,
	cursor: number,
	defs: readonly SlashDefinition[],
): SlashTrigger | null {
	const safeCursor = Math.max(0, Math.min(cursor, text.length));
	const before = text.slice(0, safeCursor);

	// 1. Subcommand stage: `/cmd <argPrefix>` (no second space yet, so typing free args after a subcommand closes the popup).
	const subMatch = /^(\s*)(\/[^\s/]+)\s+([^\s\n]*)$/.exec(before);
	if (subMatch && !before.includes("\n")) {
		const cmdToken = subMatch[2].toLowerCase();
		const argPrefix = subMatch[3];
		const def = findCommandByToken(defs, cmdToken);
		if (def && def.subcommands.length > 0) {
			const q = argPrefix.toLowerCase();
			const replaceFrom = safeCursor - argPrefix.length;
			const replaceTo = tokenEndAt(text, safeCursor);
			const matched = def.subcommands
				.filter((sub) => {
					const s = sub.toLowerCase();
					return q === "" || s.startsWith(q) || s.includes(q);
				})
				.sort((a, b) => {
					if (!q) return 0;
					const al = a.toLowerCase();
					const bl = b.toLowerCase();
					const ar = al === q ? 0 : al.startsWith(q) ? 1 : 2;
					const br = bl === q ? 0 : bl.startsWith(q) ? 1 : 2;
					if (ar !== br) return ar - br;
					return al.length - bl.length;
				})
				.slice(0, MAX_RESULTS);

			if (matched.length === 0) return null;
			return {
				stage: "subcommand",
				query: argPrefix,
				replaceFrom,
				replaceTo,
				bareRuns: q === "" && (def.source === "local" || def.argumentMode !== "options"),
				candidates: matched.map((sub) => ({
					id: `sub:${def.name}:${sub}`,
					label: sub,
					insertText: sub,
					description: `${def.name} ${sub}`,
					source: "subcommand",
					aliases: [],
					// Options mode commands like `/thinking high` or `/settings appearance` execute directly on Enter;
					// `/skills approve` or `/compress here` wait for extra args if user Tabs or keeps typing.
					submitOnEnter: def.localId === "thinking" || def.localId === "settings",
					hasSubcommands: false,
					busyAllowed: def.busyAllowed,
				})),
			};
		}
		// No subcommands defined for this command -> let user type arguments freely without popup.
		return null;
	}

	// 2. Leading command stage: `/...` at the start of the bar (single token, no second `/`).
	const cmdMatch = /^(\s*)(\/[^\s\n]*)$/.exec(before);
	if (cmdMatch && !before.includes("\n")) {
		const token = cmdMatch[2];
		if (token.slice(1).includes("/")) return null; // path like `/etc/hosts`
		const query = token.slice(1);
		const browsing = query.length === 0;
		const replaceFrom = cmdMatch[1].length;
		const replaceTo = tokenEndAt(text, safeCursor);

		const pool = browsing
			? defs.filter(
					(d) =>
						d.source !== "skill" ||
						(d.usage ?? 0) > 0 ||
						(d.origin !== undefined && d.origin !== "bundled"),
				)
			: defs;

		const scored: ScoredEntry[] = [];
		for (const def of pool) {
			const hit = scoreDefinition(def, query);
			if (hit) scored.push(hit);
		}
		scored.sort((a, b) => compareScored(a, b, browsing));

		const candidates = scored.slice(0, MAX_RESULTS).map((s) => toCommandCandidate(s, "command"));
		if (candidates.length === 0) return null;
		return {
			stage: "command",
			query,
			replaceFrom,
			replaceTo,
			candidates,
		};
	}

	// 3. Inline skill mention mid-message: `Explain this with /skill`
	const inlineMatch = /(?:^|\s)(\/[^\s/\n]*)$/.exec(before);
	if (inlineMatch) {
		const token = inlineMatch[1];
		const query = token.slice(1);
		// Avoid popping up on standalone `/` mid-sentence (e.g. `option a /` before typing space).
		if (!query) return null;
		const replaceFrom = safeCursor - token.length;
		const replaceTo = tokenEndAt(text, safeCursor);
		const skills = defs.filter((d) => d.source === "skill");
		const scored: ScoredEntry[] = [];
		for (const def of skills) {
			const hit = scoreDefinition(def, query);
			if (hit && hit.tier <= 6) scored.push(hit);
		}
		scored.sort((a, b) => compareScored(a, b, false));
		const candidates = scored.slice(0, MAX_RESULTS).map((s) => toCommandCandidate(s, "inline-skill"));
		if (candidates.length === 0) return null;
		return {
			stage: "inline-skill",
			query,
			replaceFrom,
			replaceTo,
			candidates,
		};
	}

	return null;
}

export function applySlashCompletion(
	text: string,
	trigger: SlashTrigger,
	candidate: SlashCandidate,
	options: { trailingSpace?: boolean } = {},
): { text: string; cursor: number } {
	let insertion = candidate.insertText;
	const wantTrailingSpace =
		options.trailingSpace ?? (!candidate.submitOnEnter || trigger.stage === "inline-skill" || candidate.hasSubcommands);
	if (wantTrailingSpace && !insertion.endsWith(" ")) {
		insertion += " ";
	} else if (!wantTrailingSpace) {
		insertion = insertion.trimEnd();
	}

	// Avoid doubling a space that is already right after `replaceTo`.
	const after = text.slice(trigger.replaceTo);
	const cleanInsertion = after.startsWith(" ") && insertion.endsWith(" ") ? insertion.slice(0, -1) : insertion;
	const nextText = text.slice(0, trigger.replaceFrom) + cleanInsertion + after;
	const cursor = trigger.replaceFrom + insertion.length;
	return { text: nextText, cursor };
}

export function formatSlashHelp(defs: readonly SlashDefinition[]): string {
	const locals = defs.filter((d) => d.source === "local");
	const hermes = defs.filter((d) => d.source !== "local" && d.source !== "skill");
	const skills = defs.filter((d) => d.source === "skill");

	const lines: string[] = [];
	const pushSection = (title: string, items: readonly SlashDefinition[]) => {
		if (items.length === 0) return;
		lines.push(`**${title}**`);
		for (const item of items) {
			const aliasNote = item.aliases.length > 0 ? ` (${item.aliases.join(", ")})` : "";
			const subNote =
				item.subcommands.length > 0 ? ` \`[${item.subcommands.slice(0, 6).join("|")}${item.subcommands.length > 6 ? "|…" : ""}]\`` : "";
			lines.push(`- \`${item.name}\`${aliasNote}${subNote} — ${item.description}`);
		}
		lines.push("");
	};

	pushSection("Odysseus", locals);
	pushSection("Hermes", hermes.slice(0, 20));
	if (hermes.length > 20) {
		lines.push(`…and ${hermes.length - 20} more Hermes commands. Type \`/\` to search all of them.`);
		lines.push("");
	}
	if (skills.length > 0) {
		lines.push(`**Skills (${skills.length})**`);
		lines.push("Type `/<skill>` anywhere in a prompt to search and insert a skill.");
	}
	return lines.join("\n").trim();
}
