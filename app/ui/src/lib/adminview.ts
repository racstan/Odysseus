// What Settings > Model, Tasks and Add-ons show, apart from the calls (admin.ts): plain functions
// of what Hermes answered, so they run in tests without the shell.
import type { AddonHit, AddonKind, ApprovalMode, ComputerUseInfo, ProviderInfo, TaskInfo } from "./protocol.ts";

/** Hermes's three approval modes, in plain words. */
export const APPROVAL_CHOICES: { value: ApprovalMode; label: string; hint: string }[] = [
	{ value: "manual", label: "Ask every time", hint: "Hermes asks before it runs anything that could change your computer." },
	{ value: "smart", label: "Ask when risky", hint: "Hermes judges each step and asks only when it looks risky." },
	{ value: "off", label: "Never ask", hint: "Hermes runs everything without asking. Only for a thread you watch." },
];

export const approvalHint = (mode: ApprovalMode) => APPROVAL_CHOICES.find((c) => c.value === mode)?.hint ?? "";

/** The model part of a `provider:model` id; empty when there is none. */
export function modelName(id: string | undefined): string {
	if (!id) return "";
	const at = id.indexOf(":");
	return (at < 0 ? id : id.slice(at + 1)).trim();
}

/** Settings' note when the current thread's model is not the default: null when they agree or the thread's is unknown. */
export function threadModelNote(threadModel: string | undefined, provider: string, model: string): string | null {
	if (!threadModel || !model) return null;
	if (threadModel === `${provider}:${model}` || modelName(threadModel) === model) return null;
	return `This chat uses ${modelName(threadModel)}; new chats use ${model}.`;
}

/** The thinking levels Hermes knows, lightest first: a copy for when Hermes can't say (no thread up). */
export const THINKING_CHOICES = ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"];

/** The thinking levels Settings offers: Hermes's own list when it gave one, else the copy. */
export function thinkingChoices(offered: string[] | undefined): string[] {
	return offered?.length ? offered : THINKING_CHOICES;
}

/** The kinds of add-on, as the tabs of Settings > Add-ons. */
export const ADDON_TABS: { kind: AddonKind; label: string; empty: string; blurb: string }[] = [
	{ kind: "plugins", label: "Plugins", empty: "No plugins.", blurb: "Code that gives Hermes new abilities. Install one by its catalog name or owner/repo." },
	{ kind: "skills", label: "Skills", empty: "No skills.", blurb: "Instructions Hermes follows for a kind of job. Turn one off to stop Hermes using it." },
	{ kind: "mcp", label: "MCP servers", empty: "No MCP servers yet. Browse the catalog to add one.", blurb: "Outside services Hermes can reach, such as a calendar or a wiki." },
	{ kind: "toolsets", label: "Toolsets", empty: "No toolsets.", blurb: "Groups of tools. Turn a group off to keep Hermes from using any of them." },
];

/** What a provider's model list offers, with the model in use first if Hermes doesn't list it. */
export function modelChoices(provider: ProviderInfo | undefined, current: string): { value: string; label: string }[] {
	const models = provider?.models ?? [];
	const list = current && !models.includes(current) ? [current, ...models] : models;
	return list.map((m) => ({ value: m, label: m }));
}

/** A provider's row in the picker: signed-in providers first, the rest marked. */
export function providerOptions(providers: ProviderInfo[]): { value: string; label: string; hint?: string; group: string }[] {
	return providers.map((p) => ({ value: p.slug, label: p.name, group: p.authenticated ? "Ready to use" : "Needs sign-in" }));
}

/** "Today at 08:00", "Tomorrow at 08:00", else the date; empty when there is no time. */
export function nextRunText(iso: string | undefined, now: Date = new Date()): string {
	if (!iso) return "";
	const at = new Date(iso);
	if (Number.isNaN(at.getTime())) return "";
	const time = at.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
	const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
	const days = Math.round((day(at) - day(now)) / 86_400_000);
	if (days === 0) return `Today at ${time}`;
	if (days === 1) return `Tomorrow at ${time}`;
	return `${at.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" })} at ${time}`;
}

/** The second line of a task: its schedule and, unless paused, when it runs next. */
export function taskLine(task: TaskInfo, now: Date = new Date()): string {
	if (task.paused) return `${task.schedule || "No schedule"} · Paused`;
	const next = nextRunText(task.nextRun, now);
	return [task.schedule, next].filter(Boolean).join(" · ");
}

/** Counts for a page of hub results: "Page 2 of 9". */
export const pageText = (page: number, total: number) => `Page ${page} of ${Math.max(total, 1)}`;

/** An add-on hit's button: Install, or a plain "Installed". */
export const hitLabel = (hit: AddonHit) => (hit.installed ? "Installed" : "Install");

/** One line about the computer-use driver, for the card in Settings > Add-ons. */
export function driverText(driver: ComputerUseInfo["driver"]): string {
	if (driver.problem) return `cua-driver needs attention: ${driver.problem}`;
	if (!driver.installed) return "cua-driver is not installed";
	return driver.version ? `cua-driver ${driver.version} is installed` : "cua-driver is installed";
}

/** Whether the card offers "Install cua-driver" (missing or broken). */
export const driverNeedsInstall = (driver: ComputerUseInfo["driver"]) => !driver.installed;

/** The last few progress lines of an install, oldest first. */
export const progressTail = (lines: string[], count = 3) => lines.slice(-count);

/** The message of a failed call, as one line. */
export function errorText(error: unknown): string {
	const text = error instanceof Error ? error.message : String(error);
	return text.replace(/\s+/g, " ").trim() || "Something went wrong.";
}
