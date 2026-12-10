<script lang="ts">
	// History (SPEC §8): the Hermes sessions Odysseus started. Read and search threads and actions;
	// restore one as the current thread. The session list folds away, and the choice is remembered.
	import type { HistoryEntry, TranscriptItem } from "../lib/protocol.ts";
	import "../lib/theme.css";
	import GreekKey from "../lib/GreekKey.svelte";
	import { followSystemScheme } from "../lib/appearance.svelte.ts";
	import { onHermes, onSettingsChanged, shell } from "../lib/shell.ts";
	import TranscriptList from "../main/TranscriptList.svelte";

	// The Greek-key band under the header (Settings > Appearance > Greek touches), live.
	let greekKey = $state(true);
	$effect(() => {
		void shell.settingsGet().then((s) => (greekKey = s.appearance?.greekKey !== false)).catch(() => {});
		const off = onSettingsChanged((s) => (greekKey = s.appearance?.greekKey !== false));
		return () => void off.then((stop) => stop()).catch(() => {});
	});

	let query = $state("");
	let entries: HistoryEntry[] = $state([]);
	let selected: HistoryEntry | null = $state(null);
	let items: TranscriptItem[] = $state([]);
	let loading = $state(true);
	let restoring = $state(false);
	let reading = $state(false);
	let error = $state("");
	let readVersion = 0;

	async function load() {
		loading = true;
		error = "";
		try {
			entries = await shell.call<HistoryEntry[]>({ type: "history_list", query: query.trim() || undefined });
		} catch {
			error = "Could not load history. Try again.";
			entries = [];
		}
		loading = false;
		const fresh = selected ? entries.find((e) => e.id === selected?.id) : undefined;
		if (!fresh) return open(entries[0] ?? null);
		// Keep the open conversation in step with the list: whether it is current, and its
		// messages once it has moved on (a reply ended, it was restored and written to).
		const moved = fresh.updatedAt !== selected?.updatedAt;
		selected = fresh;
		if (moved) await open(fresh, true);
	}

	/** Show `entry`; `quiet` re-reads the one already open without the loading line. */
	async function open(entry: HistoryEntry | null, quiet = false) {
		selected = entry;
		if (entry) error = "";
		const version = ++readVersion;
		if (!quiet) reading = true;
		try {
			const result = entry ? await shell.call<TranscriptItem[]>({ type: "history_read", sessionId: entry.id }) : [];
			if (version === readVersion) items = result;
		} catch {
			if (version === readVersion) {
				items = [];
				error = "Could not read this conversation. Try again.";
			}
		} finally {
			if (version === readVersion) reading = false;
		}
	}

	async function restore() {
		if (!selected) return;
		restoring = true;
		try {
			await shell.call({ type: "history_restore", sessionId: selected.id });
			await load();
		} catch {
			error = "Could not restore this conversation. Try again.";
		} finally {
			restoring = false;
		}
	}

	$effect(() => {
		void query;
		const timer = setTimeout(load, 200);
		return () => clearTimeout(timer);
	});

	// The page follows the OS light or dark scheme, live, not Odysseus' theme (SPEC §4).
	$effect(() => followSystemScheme());

	$effect(() => {
		const unlisten = onHermes((m) => {
			if (m.type === "thread_changed" || m.type === "reply_end" || m.type === "title") void load();
		});
		return () => void unlisten.then((u) => u());
	});

	const dateFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
	/** Hermes gives no time for some sessions (0). */
	const when = (at: number) => (at > 0 ? ` · ${dateFormat.format(at)}` : "");

	const NAV_KEY = "odysseus.history.listCollapsed";
	let collapsed = $state(localStorage.getItem(NAV_KEY) === "1");
	function toggleList() {
		collapsed = !collapsed;
		localStorage.setItem(NAV_KEY, collapsed ? "1" : "0");
	}
</script>

<main class:collapsed>
	<aside hidden={collapsed}>
		<button type="button" class="fold" aria-label="Hide the list" title="Hide the list" onclick={toggleList}>&lsaquo;</button>
		<input type="search" bind:value={query} placeholder="Search history" aria-label="Search history" />
		<ul>
			{#each entries as entry (entry.id)}
				<li>
					<button type="button" class:active={selected?.id === entry.id} aria-current={selected?.id === entry.id ? "true" : undefined} title={entry.title || "Untitled"} onclick={() => open(entry)}>
						<span class="title">{entry.title || "Untitled"}</span>
						<span class="meta">
							{entry.current ? "Current thread" : entry.kind === "action" ? "Action" : "Thread"}{when(entry.updatedAt)}
						</span>
					</button>
				</li>
			{:else}
				<li class="empty">{loading ? "Loading…" : query ? "No matches." : "No history yet."}</li>
			{/each}
		</ul>
	</aside>

	<section aria-label="History preview">
		{#if error}<p class="feedback" role="alert">{error}</p>{/if}
		{#if selected}
			<header class:greek-key={greekKey}>
				{#if collapsed}
					<button type="button" class="fold" aria-label="Show the list" title="Show the list" onclick={toggleList}>&rsaquo;</button>
				{/if}
				<h1>{selected.title || "Untitled"}</h1>
				{#if selected.kind === "thread" && !selected.current}
					<button type="button" class="primary" disabled={restoring} onclick={restore}>Restore as current</button>
				{/if}
				{#if greekKey}<GreekKey />{/if}
			</header>
			<div class="read">{#if reading}<p class="feedback" role="status">Loading conversation…</p>{:else}<TranscriptList {items} live={false} />{/if}</div>
		{:else}
			<div class="placeholder"><h1>{query ? "No conversations found" : "Your history"}</h1><p>{query ? "Try a different search." : "Past conversations and quick actions will appear here."}</p></div>
		{/if}
	</section>
</main>

<style>
	:global(body) {
		background: var(--panel);
	}
	main {
		display: grid;
		grid-template-columns: 260px minmax(0, 1fr);
		height: 100%;
	}
	main.collapsed {
		grid-template-columns: minmax(0, 1fr);
	}
	aside[hidden] {
		display: none;
	}
	.fold {
		flex: none;
		width: 28px;
		height: 28px;
		margin: 10px 10px 0 auto;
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
	header .fold {
		margin: 0;
	}
	aside {
		display: flex;
		flex-direction: column;
		min-height: 0;
		border-right: 1px solid var(--line);
		background: var(--side);
	}
	input {
		margin: 4px 14px 14px;
		height: 32px;
		flex: none;
		padding: 0 10px;
		border-radius: 9px;
		border: 1px solid var(--line-strong);
		background: var(--panel-raised);
		outline: none;
	}
	input:focus {
		border-color: var(--focus);
	}
	ul {
		flex: 1;
		margin: 0;
		padding: 0 8px 12px;
		list-style: none;
		overflow-y: auto;
	}
	li button {
		display: grid;
		gap: 2px;
		width: 100%;
		padding: 8px 10px;
		border: 0;
		border-radius: 9px;
		background: none;
		text-align: left;
		cursor: pointer;
	}
	li button:hover {
		background: rgb(var(--ink) / 0.03);
	}
	li button.active {
		background: var(--panel-raised);
	}
	.title {
		overflow-wrap: anywhere;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
		font-size: 13px;
	}
	.meta {
		font-size: 11px;
		color: var(--muted);
	}
	.empty {
		padding: 12px 10px;
		color: var(--faint);
		font-size: 13px;
	}
	section {
		min-width: 0;
		display: flex;
		flex-direction: column;
		min-height: 0;
	}
	header {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 16px 18px 12px;
		border-bottom: 1px solid var(--line);
	}
	h1 {
		flex: 1;
		margin: 0;
		font-size: 15px;
		font-weight: 600;
		overflow: hidden;
		text-overflow: ellipsis;
		overflow-wrap: anywhere;
	}
	.placeholder { margin: auto; padding: 28px; color: var(--muted); text-align: center; }
	.placeholder h1 { color: var(--text); }
	.feedback { margin: 0; padding: 18px; color: var(--muted); }
	.feedback[role="alert"] { color: var(--error); }
	.read {
		flex: 1;
		min-height: 0;
		padding-top: 12px;
	}
	.primary {
		flex: none;
		height: 32px;
		padding: 0 14px;
		border-radius: 999px;
		border: 0;
		background: var(--accent);
		color: var(--on-accent);
		font-weight: 600;
		cursor: pointer;
	}

	.primary:disabled {
		opacity: 0.45;
	}
</style>
