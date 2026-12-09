// Settings > Model, Tasks and Add-ons: typed calls to the shell's admin bridge, which asks Hermes
// itself (docs/ARCHITECTURE.md, "Settings"). The display helpers are in adminview.ts.
import type { AddonInfo, AddonKind, AddonPage, ApprovalMode, ComputerUseInfo, HermesSettings, TaskInfo } from "./protocol.ts";
import { shell } from "./shell.ts";

export const admin = {
	settings: () => shell.call<HermesSettings>({ type: "hermes_settings" }),
	refreshModels: () => shell.call<HermesSettings>({ type: "models_refresh" }),
	setModel: (provider: string, model: string) => shell.call<void>({ type: "model_set", provider, model }),
	/** Opens Hermes's own sign-in in a console window; resolves at once. */
	signIn: (provider: string) => shell.call<void>({ type: "sign_in", provider }),
	setMemory: (on: boolean) => shell.call<void>({ type: "memory_set", on }),
	setApprovals: (mode: ApprovalMode) => shell.call<void>({ type: "approvals_set", mode }),
	setThinkingDefault: (level: string) => shell.call<void>({ type: "thinking_default_set", level }),
	computerUse: () => shell.call<ComputerUseInfo>({ type: "computer_use" }),
	setComputerUse: (on: boolean) => shell.call<void>({ type: "computer_use_set", on }),
	/** Resolves with the driver's new state; the lines Hermes prints arrive as `install_progress` events. */
	installDriver: () => shell.call<ComputerUseInfo>({ type: "computer_use_install" }),
	tasks: () => shell.call<TaskInfo[]>({ type: "tasks_list" }),
	setTask: (id: string, action: "pause" | "resume" | "remove") => shell.call<void>({ type: "task_set", id, action }),
	addons: (kind: AddonKind) => shell.call<AddonInfo[]>({ type: "addons_list", kind }),
	setAddon: (kind: AddonKind, name: string, enabled: boolean) => shell.call<void>({ type: "addon_set", kind, name, enabled }),
	removeAddon: (kind: AddonKind, name: string) => shell.call<void>({ type: "addon_remove", kind, name }),
	browse: (kind: AddonKind, query: string, page: number) => shell.call<AddonPage>({ type: "addon_browse", kind, query: query.trim() || undefined, page }),
	install: (kind: AddonKind, identifier: string) => shell.call<void>({ type: "addon_install", kind, identifier }),
};
