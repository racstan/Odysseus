<script lang="ts">
	// Settings: a list of sections on the left, one section's grouped rows on the right (SPEC §3).
	// Everything saves as you change it. The URL hash names the open section (settings.html#keys).
	// The section list folds away, and the choice is remembered.
	import { untrack } from "svelte";
	import type { ActionSpec, AddonInfo, AddonKind, AddonPage, ComputerUseInfo, HermesSettings, HermesState, TaskInfo } from "../lib/protocol.ts";
	import Combobox from "../lib/Combobox.svelte";
	import HotkeyField from "../lib/HotkeyField.svelte";
	import Select, { type SelectOption } from "../lib/Select.svelte";
	import Switch from "../lib/Switch.svelte";
	import { duplicates, effectiveBinding, storedBinding } from "../lib/hotkey.ts";
	import "../lib/theme.css";
	import GreekKey from "../lib/GreekKey.svelte";
	import { applyFaceTheme, followSystemScheme } from "../lib/appearance.svelte.ts";
	import { appearanceOf } from "../lib/appearance.ts";
	import AppearancePicker from "../lib/eyes/AppearancePicker.svelte";
	import { defaultSettings } from "../lib/defaults.ts";
	import type { Settings } from "../lib/settings.ts";
	import { admin } from "../lib/admin.ts";
	import { ADDON_TABS, APPROVAL_CHOICES, thinkingChoices, threadModelNote, approvalHint, driverNeedsInstall, driverText, errorText, hitLabel, modelChoices, pageText, progressTail, providerOptions, taskLine } from "../lib/adminview.ts";
	import { HERMES_LIMITS, THINKING_COPY } from "../lib/limits.ts";
	import { type AltGrReport, type HotkeysStatus, onHermes, onHermesChanged, onHotkeysStatus, onSettingsChanged, onUi, onUpdateStatus, shell, type UpdateStatus } from "../lib/shell.ts";

	const OUTPUTS: { value: ActionSpec["output"]; label: string }[] = [
		{ value: "replace", label: "Replace text" },
		{ value: "show", label: "Show reply" },
		{ value: "agent", label: "Use tools" },
	];
	const DEFAULT_ACTIONS = defaultSettings().actions;

	let settings = $state<Settings | null>(null);
	// The page follows the OS scheme; Odysseus' theme shows only in the pill previews (SPEC §4).
	$effect(() => followSystemScheme());
	$effect(() => applyFaceTheme(settings));
	let hotkeys: HotkeysStatus = $state({ failed: [] });
	let update: UpdateStatus = $state({ state: "idle" });
	let version = $state("");
	let confirmReset: "page" | "all" | null = $state(null);
	let altGr = $state<AltGrReport | null>(null);
	let hermes = $state<HermesState | null>(null);
	const installUrl = $derived(hermes?.state === "missing" ? hermes.installUrl : "");
	let hermesHome = $state("");

	/** The section list is folded away; remembered across openings. */
	const NAV_KEY = "odysseus.settings.navCollapsed";
	let navCollapsed = $state(localStorage.getItem(NAV_KEY) === "1");
	function toggleNav() {
		navCollapsed = !navCollapsed;
		localStorage.setItem(NAV_KEY, navCollapsed ? "1" : "0");
	}

	function hermesLine(state: HermesState | null): string {
		switch (state?.state) {
			case "missing":
				return "Hermes Agent is not installed.";
			case "starting":
				return state.firstRun ? "Starting. The first start takes a few minutes." : "Starting…";
			case "ready":
				return `Running, version ${state.version}.`;
			case "failed":
				return state.message;
			default:
				return "Waiting for Hermes to report.";
		}
	}

	$effect(() => {
		void shell.settingsGet().then((s) => (settings = s));
		const unlisten = onSettingsChanged((s) => {
			settings = s;
			void shell.hotkeysAltGr().then((r) => (altGr = r)).catch(() => {});
		});
		void shell.hotkeysStatus().then((s) => (hotkeys = s)).catch(() => {});
		void shell.hotkeysAltGr().then((r) => (altGr = r)).catch(() => {});
		const unlistenHotkeys = onHotkeysStatus((s) => (hotkeys = s));
		void shell.updateStatus().then((s) => (update = s)).catch(() => {});
		void shell.appVersion().then((v) => (version = v)).catch(() => {});
		const unlistenUpdates = onUpdateStatus((s) => (update = s));
		void shell.hermesStatus().then((s) => (hermes = s)).catch(() => {});
		void shell.hermesHome().then((p) => (hermesHome = p)).catch(() => {});
		const unlistenHermes = onHermes((e) => {
			if (e.type === "status") hermes = e;
			else if (e.type === "install_progress" && installing) installLines = [...installLines, e.line].slice(-20);
		});
		const unlistenUi = onUi((e) => {
			if (e.kind === "settings_section") go(e.section);
		});
		// Hermes changed something (from this window or not): read the open page again, unless a
		// call of this window is under way, which reads it itself when it ends.
		const unlistenChanged = onHermesChanged(() => {
			if (working === 0) void enter(page);
		});
		untrack(() => void enter(page));
		return () => {
			void unlistenChanged.then((u) => u());
			void unlisten.then((u) => u());
			void unlistenHotkeys.then((u) => u());
			void unlistenUpdates.then((u) => u());
			void unlistenHermes.then((u) => u());
			void unlistenUi.then((u) => u());
		};
	});

	// Everything outside the Model group saves on change.
	let saveTimer: ReturnType<typeof setTimeout> | undefined;
	function save(patch: Partial<Settings>, debounce = 0) {
		if (!settings) return;
		settings = { ...settings, ...patch };
		clearTimeout(saveTimer);
		const next = settings;
		saveTimer = setTimeout(() => void persist(next), debounce);
	}

	/** Writes the settings; when the file can't be written, says so and shows what is really saved. */
	let saveError = $state("");
	async function persist(next: Settings): Promise<Settings | null> {
		try {
			const saved = await shell.settingsSet(next);
			saveError = "";
			return saved;
		} catch (error) {
			saveError = `Couldn't save settings: ${errorText(error)}`;
			const current = await shell.settingsGet().catch(() => null);
			if (current && settings === next) settings = current;
			return null;
		}
	}

	const hotkeyRows = $derived(
		settings
			? [
					{ label: "Open or close the bar", get: (s: Settings) => s.hotkeys.summon, key: "summon" as const },
					...actionRows(settings),
					{ label: "Ask about the selection", get: (s: Settings) => s.hotkeys.askSelection, key: "askSelection" as const },
					{ label: "Attach a screenshot", get: (s: Settings) => s.hotkeys.screenshot, key: "screenshot" as const },
					{ label: "Start a new thread", get: (s: Settings) => s.hotkeys.clear, key: "clear" as const },
					{ label: "Cycle thinking level", get: (s: Settings) => s.hotkeys.cycleThinking, key: "cycleThinking" as const },
					{ label: "Bring Odysseus here", get: (s: Settings) => s.hotkeys.bring, key: "bring" as const },
				]
			: [],
	);

	function actionRows(s: Settings) {
		return s.actions.map((action, i) => ({
			label: `Action ${i + 1}: ${action.name}`,
			get: (x: Settings) => x.hotkeys.actions[i] ?? "",
			key: i,
		}));
	}

	function setHotkey(key: (typeof hotkeyRows)[number]["key"], value: string) {
		if (!settings) return;
		const hotkeys = structuredClone($state.snapshot(settings.hotkeys));
		if (typeof key === "number") hotkeys.actions[key] = value;
		else hotkeys[key] = value;
		save({ hotkeys });
	}

	async function checkUpdates() {
		update = { state: "checking" };
		update = await shell.updateCheck().catch((e) => ({ state: "error" as const, error: String(e) }));
	}

	function updateLine(u: UpdateStatus): string {
		switch (u.state) {
			case "checking":
				return "Checking…";
			case "available":
				return `Odysseus ${u.version} is available.`;
			case "downloading":
				return `Downloading Odysseus ${u.version}…`;
			case "ready":
				return `Odysseus ${u.version} installs when you quit or restart.`;
			case "error":
				return `Couldn't check for updates${u.error ? `: ${u.error}` : "."}`;
			default:
				return version ? `Odysseus ${version}.` : "";
		}
	}

	function setAction(index: number, patch: Partial<ActionSpec>, debounce = 0) {
		if (!settings) return;
		const actions = structuredClone($state.snapshot(settings.actions));
		actions[index] = { ...(actions[index] as ActionSpec), ...patch };
		save({ actions }, debounce);
	}

	const isDefault = (action: ActionSpec, index: number) => JSON.stringify(action) === JSON.stringify(DEFAULT_ACTIONS[index]);

	/** The settings field a row's binding lives in, as `hotkeys_status` names it. */
	const fieldName = (key: (typeof hotkeyRows)[number]["key"]) => (typeof key === "number" ? `action${key + 1}` : key);
	const failedFor = (key: (typeof hotkeyRows)[number]["key"]) => hotkeys.failed.find((f) => f.name === fieldName(key));
	const leaderFailed = $derived(hotkeys.failed.find((f) => f.name === "leaderKey"));
	const altGrConflicts = $derived(altGr?.altGr ? altGr.conflicts : []);

	/** Swap Ctrl+Alt for the suggested modifiers in every binding that AltGr breaks. */
	function useSuggestion() {
		if (!settings || !altGr) return;
		const from = /^ctrl\+alt\+/i;
		const swap = (v: string) => v.replace(from, `${altGr!.suggestion}+`);
		const h = structuredClone($state.snapshot(settings.hotkeys));
		save({
			hotkeys: {
				...h,
				summon: swap(h.summon),
				actions: h.actions.map(swap),
				askSelection: swap(h.askSelection),
				screenshot: swap(h.screenshot),
				clear: swap(h.clear),
				cycleThinking: swap(h.cycleThinking),
				bring: swap(h.bring),
			},
		});
	}

	const dupes = $derived(settings ? duplicates(hotkeyRows.map((r) => r.get(settings as Settings))) : new Set<string>());
	const keysAlert = $derived(dupes.size > 0 || hotkeys.failed.length > 0 || altGrConflicts.length > 0);

	const pages = $derived([
		{ id: "actions", name: "Actions", desc: "Select text in any app, then press the action's key.", alert: false },
		{ id: "keys", name: "Keys", desc: "Click a key, then press the new combination. Esc cancels.", alert: keysAlert },
		{ id: "appearance", name: "Appearance", desc: "How Odysseus looks and sits on your screen.", alert: false },
		{ id: "model", name: "Model", desc: "Which model Hermes uses, and how careful it is.", alert: false },
		{ id: "tasks", name: "Tasks", desc: "Things Hermes does on a schedule.", alert: false },
		{ id: "addons", name: "Add-ons", desc: "Plugins, skills, MCP servers and toolsets Hermes can use.", alert: false },
		{ id: "hermes", name: "Hermes", desc: "The agent behind Odysseus.", alert: hermes !== null && hermes.state !== "ready" && hermes.state !== "starting" },
		{ id: "app", name: "App", desc: "Startup and updates.", alert: false },
	]);
	const pageIds = ["actions", "keys", "appearance", "model", "tasks", "addons", "hermes", "app"];
	/** The section list, in two short groups so it reads at a glance. */
	const NAV_GROUPS = [
		{ label: "Controls", ids: ["actions", "keys"] },
		{ label: "Hermes", ids: ["model", "tasks", "addons", "hermes"] },
		{ label: "Odysseus", ids: ["appearance", "app"] },
	];
	/** A section id as shown; the old Eyes section is now part of Appearance. */
	const pageOf = (id: string) => {
		const known = id === "eyes" ? "appearance" : id;
		return pageIds.includes(known) ? known : "actions";
	};
	const fromHash = () => {
		// open_window with a section opens settings.html?section=… (window.rs); the hash wins after that.
		return pageOf(location.hash.slice(1) || (new URLSearchParams(location.search).get("section") ?? ""));
	};
	let page = $state(fromHash());
	let content: HTMLElement | undefined = $state();

	async function resetSettings(scope: string) {
		confirmReset = null;
		clearTimeout(saveTimer); // a pending edit must not undo the reset
		settings = await shell.settingsReset(scope);
	}

	async function resetPillPosition() {
		clearTimeout(saveTimer);
		// Take the cleared positions, so a later save can't write the old ones back.
		settings = await shell.pillResetPosition();
	}

	/** Pages the shell can reset (settings::RESET_SCOPES); others show no Reset group. */
	const RESET_PAGES = ["actions", "keys", "appearance", "app"];

	function go(id: string) {
		confirmReset = null;
		page = pageOf(id);
		history.replaceState(null, "", `#${page}`);
		content?.scrollTo(0, 0);
		void enter(page);
	}

	// ── Hermes: Model, Tasks, Add-ons ──
	// Each page asks Hermes when it opens and again after every change. A call shows as busy
	// (`working`) and fails inline (`pageError`).
	let working = $state(0);
	let pageError = $state("");
	let hs = $state<HermesSettings | null>(null);
	let draftProvider = $state("");
	let draftModel = $state("");
	let signInSent = $state(false);
	let tasks = $state<TaskInfo[] | null>(null);
	let confirmRemove = $state("");
	let tab = $state<AddonKind>("plugins");
	let addons = $state<Partial<Record<AddonKind, AddonInfo[]>>>({});
	let browsing = $state(false);
	let query = $state("");
	let hits = $state<AddonPage | null>(null);
	let installText = $state("");
	// Computer use (a card above the add-on tabs): the toolset switch and Hermes's driver.
	let computer = $state<ComputerUseInfo | null>(null);
	let installing = $state(false);
	let installLines = $state<string[]>([]);
	let installError = $state("");
	const tabInfo = $derived(ADDON_TABS.find((t) => t.kind === tab) ?? ADDON_TABS[0]!);
	const draftProviderInfo = $derived(hs?.providers.find((p) => p.slug === draftProvider));
	const threadNote = $derived(hs ? threadModelNote(hs.threadModel, hs.model.provider, hs.model.model) : null);
	const modelDirty = $derived(!!hs && (draftProvider !== hs.model.provider || draftModel.trim() !== hs.model.model));

	/** Runs one Hermes call; its failure shows on the page. */
	async function run(call: () => Promise<unknown>): Promise<boolean> {
		working += 1;
		pageError = "";
		try {
			await call();
			return true;
		} catch (error) {
			pageError = errorText(error);
			return false;
		} finally {
			working -= 1;
		}
	}

	/** Reads what a page shows. */
	async function enter(id: string) {
		if (id === "model") await loadModel();
		else if (id === "tasks") await loadTasks();
		else if (id === "addons") await Promise.all([loadAddons(tab), loadComputer()]);
	}

	async function loadModel() {
		await run(async () => {
			const fresh = await admin.settings();
			const keep = untrack(() => modelDirty);
			hs = fresh;
			if (!keep) {
				draftProvider = fresh.model.provider;
				draftModel = fresh.model.model;
			}
		});
	}

	/** The Refresh button: Hermes asks the providers for their model lists again. */
	let refreshing = $state(false);
	async function refreshModels() {
		refreshing = true;
		await run(async () => {
			const fresh = await admin.refreshModels();
			const keep = untrack(() => modelDirty);
			hs = fresh;
			if (!keep) {
				draftProvider = fresh.model.provider;
				draftModel = fresh.model.model;
			}
		});
		refreshing = false;
	}

	/** A change to Hermes, then a fresh read: after a failed change too, as Hermes may have done half of it. */
	async function change(call: () => Promise<unknown>, reload: () => Promise<void>) {
		const failed = !(await run(call));
		const message = pageError;
		await reload();
		if (failed) pageError = message;
	}

	function pickProvider(slug: string) {
		draftProvider = slug;
		const info = hs?.providers.find((p) => p.slug === slug);
		draftModel = slug === hs?.model.provider ? hs.model.model : (info?.models[0] ?? "");
	}

	const applyModel = () => change(() => admin.setModel(draftProvider, draftModel.trim()), loadModel);
	/** The current chat keeps the model it started with; this moves it to the one new chats use. */
	const useInThisChat = () => hs && change(() => admin.setModel(hs!.model.provider, hs!.model.model), loadModel);
	async function signIn() {
		if (await run(() => admin.signIn(draftProvider))) signInSent = true;
	}

	async function loadTasks() {
		await run(async () => (tasks = await admin.tasks()));
	}

	function taskAction(id: string, action: "pause" | "resume" | "remove") {
		confirmRemove = "";
		return change(() => admin.setTask(id, action), loadTasks);
	}

	async function loadAddons(kind: AddonKind) {
		await run(async () => (addons[kind] = await admin.addons(kind)));
	}

	async function loadComputer() {
		await run(async () => (computer = await admin.computerUse()));
	}

	/** Hermes installs its driver; the lines it prints show while it works. */
	async function installDriver() {
		installLines = [];
		installError = "";
		installing = true;
		const ok = await run(async () => (computer = await admin.installDriver()));
		installing = false;
		if (!ok) {
			installError = pageError;
			pageError = "";
		}
	}

	function openTab(kind: AddonKind) {
		tab = kind;
		browsing = false;
		hits = null;
		query = "";
		confirmRemove = "";
		pageError = "";
		void loadAddons(kind);
	}

	function setAddon(addon: AddonInfo, enabled: boolean) {
		return change(() => admin.setAddon(tab, addon.id, enabled), () => loadAddons(tab));
	}

	function removeAddon(addon: AddonInfo) {
		confirmRemove = "";
		return change(() => admin.removeAddon(tab, addon.id), () => loadAddons(tab));
	}

	async function browse(at = 1) {
		await run(async () => (hits = await admin.browse(tab, query, at)));
	}

	function openBrowse() {
		browsing = true;
		void browse(1);
	}

	async function installHit(identifier: string) {
		const done = await run(() => admin.install(tab, identifier));
		const message = pageError;
		await Promise.all([loadAddons(tab), hits ? browse(hits.page) : Promise.resolve()]);
		if (!done) pageError = message;
	}

	async function installTyped() {
		const text = installText.trim();
		if (!text) return;
		const done = await run(() => admin.install(tab, text));
		const message = pageError;
		if (done) installText = "";
		await loadAddons(tab);
		if (!done) pageError = message;
	}

	/** Auto-collapse delays on offer, in seconds (5 s–30 min), plus a value set in the file that isn't one of them. */
	function collapseOptions(current: number): SelectOption<number>[] {
		const seconds = [5, 10, 15, 30, 45, 60, 120, 180, 300, 600, 900, 1200, 1800];
		if (!seconds.includes(current)) seconds.push(current);
		const label = (s: number) => (s < 60 ? `${s} seconds` : s % 60 ? `${Math.floor(s / 60)} min ${s % 60} s` : s === 60 ? "1 minute" : `${s / 60} minutes`);
		return seconds.sort((a, b) => a - b).map((s) => ({ value: s, label: label(s) }));
	}
</script>
<svelte:window
	onhashchange={() => {
		page = fromHash();
		void enter(page);
	}}
	onfocus={() => {
		// Back from Hermes's sign-in window: see whether it worked.
		if (signInSent && page === "model" && working === 0) void loadModel();
	}}
/>

<div class="shell" class:folded={navCollapsed}>
	<nav aria-label="Settings sections" hidden={navCollapsed}>
		<p class="brand">
			<svg class="mark" viewBox="0 0 40 24" aria-hidden="true">
				<rect width="40" height="24" rx="12" fill="#13161c" />
				<rect x="10" y="7.5" width="9" height="9" rx="2.8" fill="var(--accent)" />
				<rect x="21" y="7.5" width="9" height="9" rx="2.8" fill="var(--accent)" />
			</svg>
			Settings
			<button type="button" class="fold" aria-label="Hide the section list" title="Hide the section list" onclick={toggleNav}>&lsaquo;</button>
		</p>
		{#each NAV_GROUPS as group (group.label)}
			<p class="nav-label" id="nav-{group.label}">{group.label}</p>
			<ul aria-labelledby="nav-{group.label}">
				{#each pages.filter((p) => group.ids.includes(p.id)) as p (p.id)}
					<li>
						<button type="button" class:current={page === p.id} aria-current={page === p.id ? "page" : undefined} onclick={() => go(p.id)}>
							{p.name}
							{#if p.alert}<span class="alert" aria-label="Needs attention"></span>{/if}
						</button>
					</li>
				{/each}
			</ul>
		{/each}
		{#if version}
			<p class="version">
				<span class="mono">Odysseus {version}</span>
				{#if update.state === "ready"}<span class="update-dot" aria-label="Update ready"></span>{/if}
			</p>
		{/if}
	</nav>

	<main bind:this={content}>
		{#if settings}
			{@const current = pages.find((p) => p.id === page) ?? pages[0]}
			<header class:greek-key={settings?.appearance.greekKey !== false}>
				{#if navCollapsed}
					<button type="button" class="fold open" aria-label="Show the section list" title="Show the section list" onclick={toggleNav}>&rsaquo;</button>
				{/if}
				<h2>{current.name}</h2>
				<p>{current.desc}</p>
				{#if settings?.appearance.greekKey !== false}<GreekKey />{/if}
			</header>
			{#if saveError}
				<p class="message bad" role="alert">{saveError}</p>
			{/if}
			{#snippet status()}
				<p class="message" class:bad={!!pageError} role={pageError ? "alert" : "status"}>{pageError || (working > 0 ? "Asking Hermes…" : "")}</p>
			{/snippet}

			{#if page === "actions"}
				<div class="group actions">
					{#each settings.actions as action, i (i)}
						{@const key = settings.hotkeys.actions[i] ? effectiveBinding(settings.hotkeys.actions[i] ?? "", settings.leaderKey) : "No key"}
						<div class="action">
							<div class="action-main">
								<span class="mono key" title="Action {i + 1}">{key}</span>
								<input
									class="name"
									aria-label="Action {i + 1} name"
									value={action.name}
									oninput={(e) => setAction(i, { name: e.currentTarget.value }, 400)}
								/>
								<Select class="output" label="Action {i + 1} result" options={OUTPUTS} value={action.output} onchange={(output) => setAction(i, { output })} />
								<div class="action-toggles">
									{#if action.output !== "agent"}
										<span class="toggle" title="Use the conversation as context">
											<Switch label="Action {i + 1}: use the conversation as context" checked={action.useThreadContext} onchange={(v) => setAction(i, { useThreadContext: v })} />
											<span class="long">Use the conversation as context</span><span class="brief">Context</span>
										</span>
									{/if}
								</div>
							</div>
							<div class="action-prompt">
								<textarea
									rows="1"
									aria-label="Action {i + 1} prompt"
									value={action.prompt}
									oninput={(e) => setAction(i, { prompt: e.currentTarget.value }, 500)}
								></textarea>
								{#if DEFAULT_ACTIONS[i] && !isDefault(action, i)}
									<button type="button" class="btn ghost" title="Reset to default" onclick={() => setAction(i, structuredClone(DEFAULT_ACTIONS[i] as ActionSpec))}>Reset</button>
								{/if}
							</div>
						</div>
					{/each}
				</div>
			{:else if page === "keys"}
				{#if altGrConflicts.length > 0}
					<div class="notice">
						<p>Your keyboard layout uses Ctrl+Alt to type characters, so some of these keys won't work.</p>
						<button type="button" class="btn" onclick={useSuggestion}>Use {altGr?.suggestion} instead</button>
					</div>
				{/if}
				<div class="group">
					{#each hotkeyRows as row (row.label)}
						{@const value = row.get(settings)}
						{@const failed = failedFor(row.key)}
						<div class="row">
							<div class="label">
								<span class="title">{row.label}</span>
								{#if dupes.has(value.toLowerCase())}<span class="desc bad">Used twice</span>
								{:else if failed}<span class="desc bad">Another app already uses this</span>{/if}
							</div>
							<div class="inline end">
								{#if value && row.key !== "summon"}<button type="button" class="btn ghost" aria-label="Clear {row.label}" onclick={() => setHotkey(row.key, "")}>Clear</button>{/if}
								<HotkeyField
									label={row.label}
									value={value ? effectiveBinding(value, settings.leaderKey) : "None"}
									conflict={dupes.has(value.toLowerCase())}
									onchange={(v) => setHotkey(row.key, storedBinding(v, settings?.leaderKey))}
								/>
							</div>
						</div>
					{/each}
				</div>
				<h3>Leader key</h3>
				<div class="group">
					<div class="row">
						<div class="label">
							<span class="title">Leader key</span>
							{#if leaderFailed}<span class="desc bad">Another app already uses this</span>
							{:else}<span class="desc">Replaces Ctrl+Alt in every key above, e.g. F13 on a programmable keyboard.</span>{/if}
						</div>
						<div class="inline end">
							{#if settings.leaderKey}<button type="button" class="btn ghost" onclick={() => save({ leaderKey: null })}>Clear</button>{/if}
							<HotkeyField label="Leader key" value={settings.leaderKey ?? "None"} onchange={(v) => save({ leaderKey: v })} />
						</div>
					</div>
				</div>
			{:else if page === "appearance"}
				<div class="group">
					<div class="row">
						<div class="label"><span class="title">Size</span></div>
						<Select
							label="Size"
							options={[
								{ value: "small", label: "Small" },
								{ value: "medium", label: "Medium" },
								{ value: "large", label: "Large" },
							] satisfies SelectOption<Settings["eyes"]["size"]>[]}
							value={settings.eyes.size}
							onchange={(size) => save({ eyes: { ...settings!.eyes, size } })}
						/>
					</div>
					<div class="row">
						<div class="label"><span class="title">Hide the eyes</span><span class="desc">A tray icon appears while they're hidden.</span></div>
						<Switch label="Hide the eyes" checked={settings.eyes.hidden} onchange={(v) => save({ eyes: { ...settings!.eyes, hidden: v } })} />
					</div>
					<div class="row">
						<div class="label"><span class="title">Pill position</span><span class="desc">Move the pill back to where it starts on a fresh install.</span></div>
						<button type="button" class="btn" onclick={resetPillPosition}>Reset pill position</button>
					</div>
				</div>
				<h3>Auto-collapse</h3>
				<div class="group">
					<div class="row">
						<div class="label"><span class="title">Auto-collapse</span><span class="desc">Fold the open bar back to the pill when you leave it alone. Never mid-reply or with unsent text.</span></div>
						<Switch label="Auto-collapse" checked={settings.eyes.autoCollapse} onchange={(v) => save({ eyes: { ...settings!.eyes, autoCollapse: v } })} />
					</div>
					{#if settings.eyes.autoCollapse}
						<div class="row">
							<div class="label"><span class="title">Collapse after</span><span class="desc">How long the bar waits with nothing happening.</span></div>
							<Select
								label="Collapse after"
								options={collapseOptions(settings.eyes.collapseSeconds)}
								value={settings.eyes.collapseSeconds}
								onchange={(collapseSeconds) => save({ eyes: { ...settings!.eyes, collapseSeconds } })}
							/>
						</div>
					{/if}
				</div>
				<h3>Look</h3>
				<div class="group">
					<AppearancePicker
						eyes={settings.eyes}
						appearance={appearanceOf(settings.appearance)}
						oneyes={(patch) => save({ eyes: { ...settings!.eyes, ...patch } }, 120)}
						onchange={(patch) => save({ appearance: { ...appearanceOf(settings!.appearance), ...patch } }, 120)}
					/>
				</div>
			{:else if page === "model"}
				{@render status()}
				{#if hs}
					<div class="group">
						<div class="row">
							<div class="label">
								<span class="title">Provider</span>
								{#if signInSent && draftProviderInfo && !draftProviderInfo.authenticated}
									<span class="desc">Hermes is asking for your key in a window of its own. When it says it is done, come back and check again.</span>
								{:else if draftProviderInfo && !draftProviderInfo.authenticated}
									<span class="desc">Hermes has no key for this provider yet.</span>
								{:else}
									<span class="desc">Who runs the model.</span>
								{/if}
							</div>
							<div class="inline end">
								{#if draftProviderInfo && !draftProviderInfo.authenticated}
									{#if signInSent}
										<button type="button" class="btn" disabled={working > 0} onclick={loadModel}>Check again</button>
									{/if}
									<button type="button" class="btn" disabled={working > 0} onclick={signIn}>Sign in</button>
								{/if}
								<Select label="Provider" options={providerOptions(hs.providers)} value={draftProvider} disabled={working > 0} onchange={pickProvider} />
							</div>
						</div>
						<div class="row">
							<div class="label">
								<span class="title">Model</span>
								<span class="desc">Pick one from the list or type a model name.</span>
								{#if threadNote}<span class="desc">{threadNote}</span>{/if}
							</div>
							<div class="inline end">
								{#if threadNote && !modelDirty && hs}
									<button type="button" class="btn" disabled={working > 0} onclick={useInThisChat}>Use {hs.model.model} in this chat</button>
								{/if}
								{#if modelDirty}
									<button type="button" class="btn" disabled={working > 0 || !draftProviderInfo?.authenticated || !draftModel.trim()} onclick={applyModel}>Use this model</button>
								{/if}
								<button type="button" class="btn" title="Ask the providers for their model lists again" disabled={working > 0} onclick={refreshModels}>{refreshing ? "Refreshing…" : "Refresh"}</button>
								<Combobox label="Model" bind:value={draftModel} options={modelChoices(draftProviderInfo, draftProvider === hs.model.provider ? hs.model.model : "")} placeholder="Model name" />
							</div>
						</div>
						<div class="row">
							<div class="label">
								<span class="title">Thinking</span>
								<span class="desc">How hard Hermes thinks before it answers: new threads start here, and the current one follows when it is idle.</span>
								{#if !hs.thinkingLevels?.length}<span class="desc limit">{THINKING_COPY}</span>{/if}
							</div>
							<Select label="Thinking" options={thinkingChoices(hs.thinkingLevels).map((level) => ({ value: level, label: level }))} value={hs.thinking} disabled={working > 0} onchange={(level) => change(() => admin.setThinkingDefault(level), loadModel)} />
						</div>
						<div class="row">
							<div class="label">
								<span class="title">Memory</span>
								<span class="desc">Hermes remembers what you tell it and what it learns about you, across threads.</span>
							</div>
							<div class="inline end"><Switch label="Memory" checked={hs.memory} disabled={working > 0} onchange={(on) => change(() => admin.setMemory(on), loadModel)} /></div>
						</div>
						<div class="row">
							<div class="label">
								<span class="title">Permission prompts</span>
								<span class="desc">{approvalHint(hs.approvals)}</span>
							</div>
							<Select label="Permission prompts" options={APPROVAL_CHOICES.map((c) => ({ value: c.value, label: c.label }))} value={hs.approvals} disabled={working > 0} onchange={(mode) => change(() => admin.setApprovals(mode), loadModel)} />
						</div>
					</div>
					<p class="note">Changes apply from the next reply. Keys are kept by Hermes and never shown here.</p>
				{/if}
			{:else if page === "tasks"}
				{@render status()}
				{#if tasks}
					<div class="group">
						{#each tasks as task (task.id)}
							<div class="row" class:confirm={confirmRemove === task.id}>
								{#if confirmRemove === task.id}
									<div class="label"><span class="title bad">Remove {task.name}?</span><span class="desc">Hermes stops it and forgets it.</span></div>
									<div class="inline end">
										<button type="button" class="btn" onclick={() => (confirmRemove = "")}>Cancel</button>
										<button type="button" class="btn danger" disabled={working > 0} onclick={() => taskAction(task.id, "remove")}>Yes</button>
									</div>
								{:else}
									<div class="label">
										<span class="title">{task.name}</span>
										<span class="desc clip">{taskLine(task)}</span>
									</div>
									<div class="inline end">
										<button type="button" class="btn" disabled={working > 0} onclick={() => taskAction(task.id, task.paused ? "resume" : "pause")}>{task.paused ? "Resume" : "Pause"}</button>
										<button type="button" class="btn ghost" disabled={working > 0} onclick={() => (confirmRemove = task.id)}>Remove</button>
									</div>
								{/if}
							</div>
						{:else}
							<div class="row">
								<div class="label">
									<span class="title">No tasks yet</span>
									<span class="desc">Ask Odysseus in the bar, for example "remind me every morning at 9 to stretch". Hermes runs tasks while Odysseus is running.</span>
								</div>
							</div>
						{/each}
					</div>
				{/if}
			{:else if page === "addons"}
				{#if computer}
					<div class="group computer">
						<div class="row">
							<div class="label">
								<span class="title">Computer use</span>
								<span class="desc">Let Hermes look at your screen and click and type for you. Hermes asks before it clicks or types unless Permission prompts is set to Never ask, and Odysseus hides itself from what Hermes sees while it works.</span>
							</div>
							<div class="inline end"><Switch label="Computer use" checked={computer.on} disabled={working > 0} onchange={(on) => change(() => admin.setComputerUse(on), loadComputer)} /></div>
						</div>
						<div class="row">
							<div class="label">
								<span class="title">Driver</span>
								<span class="desc">{driverText(computer.driver)}</span>
								{#if installing && installLines.length}
									<span class="desc progress mono">{#each progressTail(installLines) as line, i (i)}<span class="clip">{line}</span>{/each}</span>
								{:else if installing}
									<span class="desc">Installing. This can take a few minutes.</span>
								{/if}
								{#if installError}<span class="desc bad" role="alert">{installError}</span>{/if}
							</div>
							{#if driverNeedsInstall(computer.driver)}
								<div class="inline end">
									<button type="button" class={computer.on ? "btn primary" : "btn"} disabled={working > 0} onclick={installDriver}>{installing ? "Installing…" : "Install cua-driver"}</button>
								</div>
							{/if}
						</div>
					</div>
				{/if}
				<div class="tabs" role="tablist" aria-label="Kinds of add-on">
					{#each ADDON_TABS as t (t.kind)}
						<button type="button" role="tab" class="tab" class:current={tab === t.kind} aria-selected={tab === t.kind} onclick={() => openTab(t.kind)}>{t.label}</button>
					{/each}
				</div>
				{@render status()}
				{@const list = addons[tab]}
				{#if list}
					<div class="group">
						{#each list as addon (addon.id)}
							{@const key = `${tab}:${addon.id}`}
							<div class="row" class:confirm={confirmRemove === key}>
								{#if confirmRemove === key}
									<div class="label"><span class="title bad">Remove {addon.name}?</span><span class="desc">Hermes uninstalls it.</span></div>
									<div class="inline end">
										<button type="button" class="btn" onclick={() => (confirmRemove = "")}>Cancel</button>
										<button type="button" class="btn danger" disabled={working > 0} onclick={() => removeAddon(addon)}>Yes</button>
									</div>
								{:else}
									<div class="label">
										<span class="title">{addon.name}</span>
										{#if addon.description}<span class="desc clip">{addon.description}</span>{/if}
									</div>
									<div class="inline end">
										{#if addon.removable}
											<button type="button" class="btn ghost" disabled={working > 0} onclick={() => (confirmRemove = key)}>Remove</button>
										{/if}
										<Switch label="{addon.name} on or off" checked={addon.enabled} disabled={working > 0} onchange={(on) => setAddon(addon, on)} />
									</div>
								{/if}
							</div>
						{:else}
							<div class="row"><div class="label"><span class="desc">{tabInfo.empty}</span></div></div>
						{/each}
					</div>
					<p class="note">{tabInfo.blurb} Changes apply from the next reply.</p>
				{/if}
				{#if tab === "plugins"}
					<h3>Install a plugin</h3>
					<div class="group">
						<div class="row">
							<div class="label"><span class="title">Catalog name or owner/repo</span><span class="desc">Hermes checks it before installing and turns it on.</span></div>
							<div class="inline end">
								<input aria-label="Plugin to install" bind:value={installText} placeholder="name or owner/repo" onkeydown={(e) => e.key === "Enter" && installTyped()} />
								<button type="button" class="btn" disabled={working > 0 || !installText.trim()} onclick={installTyped}>Install</button>
							</div>
						</div>
					</div>
				{:else if tab === "skills" || tab === "mcp"}
					{@const what = tab === "skills" ? "skills hub" : "catalog"}
					<h3>{tab === "skills" ? "Skills hub" : "MCP catalog"}</h3>
					<div class="group">
						{#if !browsing}
							<div class="row">
								<div class="label"><span class="title">Browse the {what}</span><span class="desc">{tab === "skills" ? "Skills Hermes can install from its hub." : "Services Hermes can connect to, approved by Nous."}</span></div>
								<div class="inline end"><button type="button" class="btn" disabled={working > 0} onclick={openBrowse}>Browse</button></div>
							</div>
						{:else}
							<div class="row">
								<div class="inline search">
									<input type="search" aria-label="Search the {what}" bind:value={query} placeholder="Search" onkeydown={(e) => e.key === "Enter" && browse(1)} />
									<button type="button" class="btn" disabled={working > 0} onclick={() => browse(1)}>Search</button>
									<button type="button" class="btn ghost" onclick={() => ((browsing = false), (hits = null))}>Close</button>
								</div>
							</div>
							{#if hits}
								{#each hits.items as hit (hit.identifier)}
									<div class="row">
										<div class="label">
											<span class="title">{hit.name}</span>
											{#if hit.description}<span class="desc clip">{hit.description}</span>{/if}
										</div>
										<div class="inline end"><button type="button" class="btn" disabled={working > 0 || hit.installed} onclick={() => installHit(hit.identifier)}>{hitLabel(hit)}</button></div>
									</div>
								{:else}
									<div class="row"><div class="label"><span class="desc">Nothing found.</span></div></div>
								{/each}
								{#if hits.totalPages > 1}
									<div class="row">
										<span class="desc">{pageText(hits.page, hits.totalPages)}</span>
										<div class="inline end">
											<button type="button" class="btn" disabled={working > 0 || hits.page <= 1} onclick={() => browse((hits?.page ?? 1) - 1)}>Previous</button>
											<button type="button" class="btn" disabled={working > 0 || hits.page >= hits.totalPages} onclick={() => browse((hits?.page ?? 1) + 1)}>Next</button>
										</div>
									</div>
								{/if}
							{/if}
						{/if}
					</div>
				{/if}
			{:else if page === "hermes"}
				<div class="group">
					<div class="row">
						<div class="label">
							<span class="title">Status</span>
							<span class="desc" class:bad={hermes?.state === "failed"}>{hermesLine(hermes)}</span>
						</div>
						{#if hermes?.state === "missing"}
							<button type="button" class="btn" onclick={() => shell.openExternal(installUrl)}>How to install</button>
						{:else if hermes?.state === "failed"}
							<button type="button" class="btn" onclick={() => shell.call({ type: "restart" }).catch(() => {})}>Try again</button>
						{/if}
					</div>
					<div class="row">
						<div class="label">
							<span class="title">Hermes home</span>
							<span class="desc mono path">{hermesHome || "…"}</span>
						</div>
						<button type="button" class="btn" onclick={() => shell.openHermesHome().catch(() => {})}>Open folder</button>
					</div>
				</div>
				<p class="note">Odysseus keeps its own Hermes home, apart from any Hermes you set up yourself. Its model, keys, memory and threads live there.</p>
				<h3>What Hermes can't do yet</h3>
				<div class="group">
					{#each HERMES_LIMITS as limit (limit.title)}
						<div class="row">
							<div class="label">
								<span class="title">{limit.title}</span>
								<span class="desc">{limit.detail}</span>
							</div>
						</div>
					{/each}
				</div>
				<p class="note">Odysseus shows what Hermes does and builds nothing Hermes lacks, so these come when Hermes adds them.</p>
			{:else if page === "app"}
				<div class="group">
					<div class="row">
						<div class="label"><span class="title">Start when I sign in</span></div>
						<Switch label="Start Odysseus when I sign in" checked={settings.launchAtLogin} onchange={(v) => save({ launchAtLogin: v })} />
					</div>
					<div class="row">
						<div class="label">
							<span class="title">New chat each launch</span>
							<span class="desc">Start fresh every time Odysseus opens instead of picking up the last chat. Past chats stay in History.</span>
						</div>
						<Switch label="Start a new chat each time Odysseus opens" checked={settings.newChatOnLaunch} onchange={(v) => save({ newChatOnLaunch: v })} />
					</div>
					<div class="row">
						<div class="label">
							<span class="title">Updates</span>
							<span class="desc" class:bad={update.state === "error"}>{updateLine(update)}</span>
						</div>
						<div class="inline">
							<Select
								label="Updates"
								options={[
									{ value: "auto", label: "Install automatically" },
									{ value: "notify", label: "Tell me, don't download" },
									{ value: "off", label: "Off" },
								] satisfies SelectOption<Settings["updates"]>[]}
								value={settings.updates}
								onchange={(updates) => save({ updates })}
							/>
							{#if update.state === "ready" || update.state === "available"}
								<button type="button" class="btn" onclick={() => shell.updateRestart()}>Restart to update</button>
							{:else}
								<button type="button" class="btn" disabled={update.state === "checking" || update.state === "downloading"} onclick={checkUpdates}>Check now</button>
							{/if}
						</div>
					</div>
				</div>
				<h3>About</h3>
				<div class="group">
					<div class="row">
						<div class="label">
							<span class="title">Odysseus{version ? ` ${version}` : ""}</span>
							<span class="desc">Source available under the PolyForm Noncommercial licence 1.0.0. No account, no telemetry.</span>
						</div>
						<div class="inline end">
							<button type="button" class="btn ghost" onclick={() => shell.openExternal("https://odysseus.ryder.pro")}>Website</button>
							<button type="button" class="btn ghost" onclick={() => shell.openExternal("https://github.com/racstan/Odysseus")}>Source code</button>
							<button type="button" class="btn" onclick={() => shell.openExternal("https://github.com/racstan/Odysseus/issues/new/choose")}>Report a problem</button>
						</div>
					</div>
				</div>
			{/if}
			{#if RESET_PAGES.includes(page)}
				<h3>Reset</h3>
				<div class="group">
					<div class="row" class:confirm={confirmReset === "page"}>
						{#if confirmReset === "page"}
							<div class="label"><span class="title bad">Reset this page?</span><span class="desc">Everything on this page goes back to its default.</span></div>
							<div class="inline end">
								<button type="button" class="btn" onclick={() => (confirmReset = null)}>Cancel</button>
								<button type="button" class="btn danger" onclick={() => resetSettings(page)}>Yes</button>
							</div>
						{:else}
							<div class="label"><span class="title">Reset this page</span><span class="desc">Put the settings on this page back to their defaults.</span></div>
							<button type="button" class="btn" onclick={() => (confirmReset = "page")}>Reset this page</button>
						{/if}
					</div>
					{#if page === "app"}
						<div class="row" class:confirm={confirmReset === "all"}>
							{#if confirmReset === "all"}
								<div class="label"><span class="title bad">Reset all settings?</span><span class="desc">Kept: your Hermes home (its model, keys, memory and threads) and History. Everything else goes back to its default.</span></div>
								<div class="inline end">
									<button type="button" class="btn" onclick={() => (confirmReset = null)}>Cancel</button>
									<button type="button" class="btn danger" onclick={() => resetSettings("all")}>Yes</button>
								</div>
							{:else}
								<div class="label"><span class="title">Reset all settings</span><span class="desc">Keeps your Hermes home and History.</span></div>
								<button type="button" class="btn" onclick={() => (confirmReset = "all")}>Reset all settings</button>
							{/if}
						</div>
					{/if}
				</div>
			{/if}
		{/if}
	</main>
</div>

<style>
	/* Settings has its own page, so it can tune the shared tokens without touching the bar. */
	:global(:root) {
		--panel: #0b0c10;
		--panel-raised: #15171c;
		--line: rgb(var(--ink) / 0.075);
		--line-strong: rgb(var(--ink) / 0.12);
		--field: #121419;
	}
	:global(body) {
		background: var(--panel);
		overflow: hidden;
	}
	:global(*) {
		scrollbar-width: thin;
		scrollbar-color: rgb(var(--ink) / 0.16) transparent;
	}
	.shell {
		display: grid;
		grid-template-columns: 200px minmax(0, 1fr);
		height: 100%;
	}
	.shell.folded {
		grid-template-columns: minmax(0, 1fr);
		grid-template-rows: minmax(0, 1fr);
	}
	nav[hidden] {
		display: none;
	}
	/* The button that folds the section list away, and the one that brings it back. */
	.fold {
		flex: none;
		width: 26px;
		height: 26px;
		margin-left: auto;
		border: 0;
		border-radius: 8px;
		background: none;
		color: var(--muted);
		font-size: 18px;
		line-height: 1;
		cursor: pointer;
	}
	.fold:hover {
		background: rgb(var(--ink) / 0.06);
		color: var(--text);
	}
	header .fold.open {
		float: left;
		margin: 0 10px 0 0;
	}
	/* A Hermes limit, next to the control it touches (lib/limits.ts). */
	.desc.limit {
		margin-top: 3px;
		font-style: italic;
	}
	.note {
		margin: 12px 2px 0;
		max-width: 60ch;
		color: var(--muted);
		font-size: 12px;
	}
	.path {
		overflow-wrap: anywhere;
		user-select: text;
	}
	.message {
		margin: 0 2px 12px;
		min-height: 1.4em;
		font-size: 12.5px;
		color: var(--muted);
	}
	.message.bad {
		color: var(--error);
	}
	/* Hermes pages: add-on tabs, long descriptions held to two lines, the combobox beside a button. */
	/* Computer use sits above the add-on tabs; Hermes's install lines stack under the driver state. */
	.group.computer {
		margin-bottom: 20px;
	}
	.progress {
		display: flex;
		flex-direction: column;
	}
	.tabs {
		display: flex;
		flex-wrap: wrap;
		gap: 4px;
		margin: 0 0 14px;
	}
	.tab {
		height: 30px;
		padding: 0 12px;
		border-radius: 7px;
		border: 1px solid transparent;
		background: none;
		color: var(--muted);
		font-size: 12.5px;
		font-weight: 500;
		cursor: pointer;
	}
	.tab:hover {
		background: rgb(var(--ink) / 0.05);
		color: var(--text);
	}
	.tab.current {
		border-color: var(--line-strong);
		background: rgb(var(--ink) / 0.06);
		color: var(--text);
	}
	.clip {
		display: -webkit-box;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		overflow: hidden;
	}
	.inline > :global(.combo) {
		flex: 0 1 260px;
		min-width: 150px;
	}
	.inline > :global(.select) {
		flex: 0 1 200px;
	}
	.inline > input {
		flex: 0 1 240px;
	}
	.row > .inline.search {
		flex: 1 1 auto;
	}
	.inline.search > input {
		flex: 1 1 auto;
	}

	/* ── navigation ── */
	nav {
		display: flex;
		flex-direction: column;
		padding: 18px 12px 14px;
		border-right: 1px solid var(--line);
		background: var(--nav);
		overflow-y: auto;
	}
	.brand {
		display: flex;
		align-items: center;
		gap: 10px;
		margin: 0 8px 18px;
		font-size: 14px;
		font-weight: 600;
		letter-spacing: -0.005em;
	}
	.mark {
		width: 30px;
		height: 18px;
		flex: none;
	}
	.nav-label {
		margin: 14px 10px 6px;
		color: var(--faint);
		font-family: var(--mono);
		font-size: 10.5px;
		font-weight: 500;
		letter-spacing: 0.08em;
		text-transform: uppercase;
	}
	.brand + .nav-label {
		margin-top: 0;
	}
	nav ul {
		display: grid;
		gap: 1px;
		margin: 0;
		padding: 0;
		list-style: none;
	}
	nav button {
		display: flex;
		align-items: center;
		justify-content: space-between;
		width: 100%;
		height: 32px;
		padding: 0 10px;
		border: 0;
		border-radius: 7px;
		background: none;
		color: var(--muted);
		font-size: 13px;
		text-align: left;
		cursor: pointer;
		transition:
			background-color 120ms ease,
			color 120ms ease;
	}
	nav button:hover {
		background: rgb(var(--ink) / 0.04);
		color: var(--text);
	}
	nav button.current {
		background: rgb(var(--ink) / 0.075);
		color: var(--text);
		font-weight: 500;
	}
	.alert {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--error);
	}
	.version {
		display: flex;
		align-items: center;
		gap: 8px;
		margin: auto 10px 0;
		padding-top: 18px;
		color: var(--faint);
	}
	.update-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--accent);
	}

	/* ── page ── */
	main {
		height: 100%;
		overflow-y: auto;
		padding: 28px 32px 48px;
		scrollbar-gutter: stable;
	}
	header {
		margin-bottom: 22px;
		padding-bottom: 18px;
		border-bottom: 1px solid var(--line);
	}
	header h2 {
		margin: 0;
		font-size: 21px;
		font-weight: 600;
		line-height: 1.25;
		letter-spacing: -0.015em;
	}
	header p {
		margin: 5px 0 0;
		max-width: 60ch;
		color: var(--muted);
		font-size: 13px;
	}
	h3 {
		margin: 28px 0 10px;
		color: var(--faint);
		font-family: var(--mono);
		font-size: 10.5px;
		font-weight: 500;
		letter-spacing: 0.08em;
		text-transform: uppercase;
	}
	header + h3,
	.group {
		border: 1px solid var(--line);
		border-radius: 10px;
		background: rgb(var(--ink) / 0.018);
	}
	.row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 20px;
		min-height: 54px;
		padding: 11px 16px;
	}
	.row + .row {
		border-top: 1px solid var(--line);
	}
	.row > :global(:not(.label)) {
		flex: 0 1 320px;
		min-width: 0;
	}
	.row > .inline.end {
		flex: none;
	}
	.row > :global(.btn),
	.row > :global(.switch),
	.row > :global(.hotkey),
	.label {
		display: grid;
		gap: 3px;
		flex: 1 1 200px;
		min-width: 0;
	}
	.title {
		font-size: 13px;
		font-weight: 500;
	}
	.desc {
		color: var(--muted);
		font-size: 12px;
		line-height: 1.45;
		text-wrap: pretty;
	}
	.confirm {
		background: color-mix(in srgb, var(--error) 6%, transparent);
	}
	.bad {
		color: var(--error);
	}
	.inline {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
	}
	.inline.end {
		justify-content: flex-end;
	}

	/* ── controls ── */
	input:not([type="checkbox"]):not([type="range"]),
	textarea {
		width: 100%;
		min-width: 0;
		height: 32px;
		padding: 0 10px;
		border-radius: 7px;
		border: 1px solid var(--line-strong);
		background-color: var(--field);
		outline: none;
		font-size: 13px;
		transition:
			border-color 120ms ease,
			box-shadow 120ms ease;
	}
	textarea {
		height: auto;
		padding: 8px 10px;
		line-height: 1.5;
		resize: vertical;
		field-sizing: content;
		min-height: 60px;
	}
	input:hover,
	textarea:hover {
		border-color: rgb(var(--ink) / 0.2);
	}
	/* The border and a soft ring are the focus mark; an outline as well would double it. */
	input:focus,
	textarea:focus {
		border-color: color-mix(in srgb, var(--accent) 70%, transparent);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
	}
	input:focus-visible,
	textarea:focus-visible {
		outline: none;
	}
	input::placeholder,
	textarea::placeholder {
		color: var(--faint);
	}
	.inline > :global(.select.level) {
		flex: 0 0 112px;
	}
	.btn {
		flex: none;
		height: 32px;
		padding: 0 12px;
		border-radius: 7px;
		border: 1px solid var(--line-strong);
		background: rgb(var(--ink) / 0.04);
		color: var(--text);
		font-size: 12.5px;
		font-weight: 500;
		white-space: nowrap;
		cursor: pointer;
		transition:
			background-color 120ms ease,
			border-color 120ms ease;
	}
	.btn:hover:not(:disabled) {
		background: rgb(var(--ink) / 0.08);
		border-color: rgb(var(--ink) / 0.2);
	}
	.btn.danger {
		border-color: transparent;
		background: var(--error);
		color: var(--on-error);
		font-weight: 600;
	}
	.btn.danger:hover:not(:disabled) {
		background: color-mix(in srgb, var(--error), white 22%);
		border-color: transparent;
	}
	.btn.ghost {
		border-color: transparent;
		background: none;
		color: var(--muted);
	}
	.btn.ghost:hover:not(:disabled) {
		background: rgb(var(--ink) / 0.05);
		color: var(--text);
	}
	button:disabled {
		opacity: 0.4;
		cursor: default;
	}

	/* ── actions ── */
	/* One list. Each action is a line of controls and its prompt: stacked in a narrow window, side
	   by side in a wide one, so nothing stretches across the page. */
	.actions {
		container-type: inline-size;
	}
	.action {
		display: grid;
		gap: 6px;
		padding: 9px 14px;
	}
	.action + .action {
		border-top: 1px solid var(--line);
	}
	.action-main {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
	}
	.action :is(input, :global(.select .trigger)) {
		height: 28px;
	}
	.key {
		flex: none;
		min-width: 68px;
		color: var(--muted);
	}
	.name {
		flex: 0 1 200px;
	}
	.action-main > :global(.select.output) {
		flex: 0 0 128px;
	}
	.action-toggles {
		flex: none;
		display: flex;
		align-items: center;
		gap: 14px;
		/* Against the right edge and as wide as two switches, so every row's fields line up even
		   when an action has only one. */
		justify-content: flex-end;
		min-width: 212px;
		margin-left: auto;
	}
	.long {
		display: none;
	}
	.action-prompt {
		display: flex;
		align-items: flex-start;
		gap: 8px;
		min-width: 0;
	}
	.action-prompt textarea {
		flex: 1 1 auto;
		min-height: 28px;
		padding: 4px 10px;
		font-size: 12.5px;
		line-height: 1.45;
		resize: none;
	}
	.action-prompt .btn {
		height: 28px;
	}
	/* Too narrow for one line: the switches drop under the name. */
	@container (max-width: 540px) {
		.action-main {
			flex-wrap: wrap;
		}
		.name {
			flex: 1 1 110px;
		}
		.action-toggles {
			flex: 0 0 100%;
			justify-content: flex-start;
			min-width: 0;
			margin-left: 76px;
		}
	}
	@container (min-width: 880px) {
		.action {
			grid-template-columns: 420px minmax(0, 1fr);
			gap: 16px;
			align-items: start;
		}
		.action-main {
			flex-wrap: wrap;
		}
		.name {
			flex: 1 1 110px;
		}
		/* Under the name, clear of the key. */
		.action-toggles {
			flex: 0 0 100%;
			justify-content: flex-start;
			min-width: 0;
			margin-left: 76px;
			gap: 18px;
		}
		.long {
			display: inline;
		}
		.brief {
			display: none;
		}
	}
	.toggle {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		white-space: nowrap;
		color: var(--muted);
		font-size: 12px;
	}

	.notice {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 12px;
		margin-bottom: 12px;
		padding: 12px 16px;
		border-radius: 10px;
		border: 1px solid color-mix(in srgb, var(--error) 40%, transparent);
		background: color-mix(in srgb, var(--error) 6%, transparent);
	}
	.notice p {
		flex: 1;
		margin: 0;
		font-size: 13px;
	}

	/* A narrow window puts the sections in a strip along the top. */
	@media (max-width: 620px) {
		.shell {
			grid-template-columns: minmax(0, 1fr);
			grid-template-rows: auto minmax(0, 1fr);
		}
		nav {
			flex-direction: row;
			align-items: center;
			padding: 10px 12px;
			border-right: 0;
			border-bottom: 1px solid var(--line);
			overflow-x: auto;
			scrollbar-width: none;
		}
		.brand,
		.nav-label,
		.version {
			display: none;
		}
		nav ul:not(:first-of-type) {
			margin-left: 2px;
			padding-left: 4px;
			border-left: 1px solid var(--line);
		}
		nav ul {
			display: flex;
		}
		nav button {
			white-space: nowrap;
			height: 30px;
		}
		main {
			padding: 20px 18px 32px;
		}
		.row {
			flex-wrap: wrap;
		}
		.row > :global(:not(.label)) {
			flex: 1 1 100%;
		}
		.row > :global(.btn),
		.row > :global(.switch),
		.row > :global(.hotkey) {
			flex: none;
		}
	}
</style>
