// The browser stand-in for the shell's admin bridge (Settings > Model, Tasks, Add-ons), used by
// mock.ts. It keeps its answers in memory so every control can be tried in the browser.
//   ?hermesdown=1   every Settings call fails, as when Hermes isn't installed
//   ?notasks=1      no scheduled tasks
//   ?nodriver=1     the computer-use driver is not installed (installing it works after a few lines)
//   ?driverfail=1   installing the driver fails
import type { AddonHit, AddonInfo, AddonKind, AddonPage, Command, ComputerUseInfo, HermesSettings, ProviderInfo, SlashCatalog, TaskInfo } from "./protocol.ts";

const params = new URLSearchParams(location.search);
const PAGE = 20;

const MODELS = ["glm-5.4", "qwen3.8-max", "kimi-k3", "deepseek-v4-pro", "minimax-m3", "claude-haiku-5-5", "grok-4.7", "step-5"];

const addon = (name: string, description: string, enabled: boolean, source = "built in", removable = false): AddonInfo => ({ id: name, name, description, enabled, removable, source });

const HUB: AddonHit[] = Array.from({ length: 45 }, (_, i) => ({
	name: `hub-skill-${i + 1}`,
	description: i % 3 === 0 ? "Read and fill in PDF forms." : "Turn rough notes into a tidy summary.",
	identifier: `official/demo/hub-skill-${i + 1}`,
	installed: false,
}));

const CATALOG: AddonHit[] = [
	["deepwiki", "Ask questions about any public repository."],
	["context7", "Up-to-date library docs and code examples."],
	["airtable", "Bases, tables, and records from your Airtable workspace."],
	["calendly", "Scheduling links, events, and invitees."],
].map(([name, description]) => ({ name: name as string, description: description as string, identifier: name as string, installed: false }));

/** Returns the answer to an admin Command, or `undefined` for one that isn't an admin command. */
export function createMockAdmin(changed: () => void, progress: (line: string) => void = () => {}) {
	let model = { provider: "opencode-go", model: "glm-5.4" };
	let memory = true;
	let approvals: HermesSettings["approvals"] = "smart";
	let thinking: HermesSettings["thinking"] = "medium";
	let computer: ComputerUseInfo = { on: false, driver: params.has("nodriver") ? { installed: false, version: null, problem: null } : { installed: true, version: "0.52.0", problem: null } };
	const signedIn = new Set(["opencode-go"]);
	const providers = (): ProviderInfo[] =>
		[
			{ slug: "opencode-go", name: "OpenCode Go", models: MODELS },
			{ slug: "openrouter", name: "OpenRouter", models: [] },
			{ slug: "anthropic", name: "Anthropic", models: ["claude-sonnet-5-5", "claude-haiku-5-5"] },
		]
			.map((p) => ({ ...p, authenticated: signedIn.has(p.slug), current: p.slug === model.provider }))
			.sort((a, b) => Number(b.authenticated) - Number(a.authenticated));
	let tasks: TaskInfo[] = params.has("notasks")
		? []
		: [
				{ id: "t1", name: "Water the plants", schedule: "every 1d", paused: false, nextRun: new Date(Date.now() + 20 * 3_600_000).toISOString() },
				{ id: "t2", name: "Weekly review", schedule: "0 9 * * 1", paused: true },
			];
	const lists: Record<AddonKind, AddonInfo[]> = {
		plugins: [addon("hermes-mobile-app-connector", "Push notifications and paired mobile device capabilities.", true, "user", true), addon("a2a-platform", "Agent-to-Agent protocol support.", false, "bundled")],
		skills: [addon("arxiv", "research", true), addon("pdf", "productivity", true, "hub", true), addon("codex", "", false)],
		mcp: [],
		toolsets: [addon("browser", "Browser automation: drive a real browser.", true), addon("web", "Search the web and read pages.", true), addon("terminal", "Run commands.", true)],
	};

	const page = (all: AddonHit[], query: string, n: number): AddonPage => {
		const words = query.toLowerCase().split(/\s+/).filter(Boolean);
		const hits = all.filter((h) => words.every((w) => `${h.name} ${h.description}`.toLowerCase().includes(w)));
		const totalPages = Math.max(1, Math.ceil(hits.length / PAGE));
		const at = Math.min(Math.max(n, 1), totalPages);
		return { items: hits.slice((at - 1) * PAGE, at * PAGE), page: at, totalPages };
	};

	return (message: Command): unknown => {
		const admin = [
			"hermes_settings", "models_refresh", "model_set", "sign_in", "memory_set", "approvals_set", "thinking_default_set", "computer_use", "computer_use_set", "computer_use_install", "tasks_list", "task_set",
			"addons_list", "addon_set", "addon_remove", "addon_browse", "addon_install", "slash_catalog",
		];
		if (!admin.includes(message.type)) return undefined;
		if (params.has("hermesdown")) throw "Hermes is not installed";
		switch (message.type) {
			case "hermes_settings":
			case "models_refresh":
				return { model, providers: providers(), memory, approvals, thinking, threadModel: "opencode-go:glm-5.4" } satisfies HermesSettings;
			case "model_set":
				model = { provider: message.provider, model: message.model };
				break;
			case "sign_in":
				// The real shell opens a console; here signing in simply works a moment later.
				setTimeout(() => {
					signedIn.add(message.provider);
					changed();
				}, 1500);
				return null;
			case "memory_set":
				memory = message.on;
				break;
			case "approvals_set":
				approvals = message.mode;
				break;
			case "thinking_default_set":
				thinking = message.level;
				break;
			case "computer_use":
				return computer;
			case "computer_use_set":
				computer = { ...computer, on: message.on };
				break;
			case "computer_use_install":
				return (async () => {
					const steps = ["Preparing the pinned cua-driver with Hermes PM...", "Downloading cua-driver 0.52.0...", "cua-driver ready: 0.52.0."];
					for (const [i, line] of steps.entries()) {
						await new Promise((r) => setTimeout(r, 700));
						if (params.has("driverfail") && i === 1) throw "Hermes refused (exit 1): download failed: no network";
						progress(line);
					}
					computer = { ...computer, driver: { installed: true, version: "0.52.0", problem: null } };
					return computer;
				})();
			case "tasks_list":
				return tasks;
			case "task_set":
				tasks = message.action === "remove" ? tasks.filter((t) => t.id !== message.id) : tasks.map((t) => (t.id === message.id ? { ...t, paused: message.action === "pause" } : t));
				break;
			case "addons_list":
				return lists[message.kind];
			case "addon_set":
				lists[message.kind] = lists[message.kind].map((a) => (a.id === message.name ? { ...a, enabled: message.enabled } : a));
				break;
			case "addon_remove":
				lists[message.kind] = lists[message.kind].filter((a) => a.id !== message.name);
				break;
			case "addon_browse":
				if (message.kind === "skills") return page(HUB, message.query ?? "", message.page ?? 1);
				if (message.kind === "mcp") return page(CATALOG, message.query ?? "", message.page ?? 1);
				throw "There is nothing to browse here";
			case "addon_install": {
				const from = message.kind === "skills" ? HUB : CATALOG;
				const hit = from.find((h) => h.identifier === message.identifier);
				if (hit) hit.installed = true;
				const name = hit?.name ?? message.identifier;
				lists[message.kind] = [...lists[message.kind], addon(name, hit?.description ?? "", true, message.kind === "skills" ? "hub" : message.kind === "plugins" ? "user" : "config", true)];
				break;
			}
			case "slash_catalog":
				return {
					commands: [
						{ name: "/new", description: "Start a new thread (fresh session ID + history)", aliases: ["/reset"], subcommands: [], kind: "command" },
						{ name: "/status", description: "Show Hermes session status and usage", aliases: [], subcommands: [], kind: "command" },
						{ name: "/compress", description: "Compress conversation context", aliases: ["/compact"], subcommands: ["here", "--preview"], kind: "command", argumentMode: "mixed" },
						{ name: "/skills", description: "Inspect, approve, or manage skills", aliases: [], subcommands: ["pending", "approve", "reject", "diff", "approval"], allowedSubcommands: ["pending", "approve", "reject", "diff", "approval"], kind: "command", argumentMode: "options" },
						...lists.skills.filter((s) => s.enabled).map((s) => ({ name: `/${s.name}`, description: s.description || "Run skill", aliases: [], subcommands: [], kind: "skill" as const, usage: 1, origin: s.source })),
					],
					retired: { "/paste": "Paste or drop images straight into the bar instead." },
				} satisfies SlashCatalog;
			default:
				return undefined;
		}
		changed();
		return null;
	};
}
