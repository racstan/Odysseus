<script lang="ts">
	// New chat and History and the context meter, with what else is pending: an update to install. In the bar until the message reaches them; then
	// they float off it so the message has the whole bar: as pills of their own in the
	// strip on the pill's far side ("pills"), or, when the pill is against that screen edge, as
	// one pill beside the attachments ("merged").
	// The model and thinking level are set only in Settings > Model, so they take no room here.
	import { effectiveBinding } from "../lib/hotkey.ts";
	import { STOP_RESUMED } from "../lib/limits.ts";
	import { shell } from "../lib/shell.ts";
	import type { MainState } from "./state.svelte.ts";

	let { app, look = "bar" }: { app: MainState; look?: "bar" | "pills" | "merged" } = $props();

	// The tooltip names the real keys: the binding with the leader key applied.
	const clearKey = $derived(app.settings?.hotkeys.clear ? effectiveBinding(app.settings.hotkeys.clear, app.settings.leaderKey) : "");
	const ctx = $derived(app.contextPercent === null ? null : Math.round(app.contextPercent));
</script>

<div class="meta" class:pills={look === "pills"} class:merged={look === "merged"}>
	{#if app.busy}
		<!-- While it works: stops it, like Esc. mousedown keeps the focus in the message box. -->
		<!-- Greyed, not disabled, for a reply taken back after a reconnect: a disabled button shows no tooltip. -->
		<button
			type="button"
			class="mono item level stop"
			class:greyed={!app.stoppable}
			aria-disabled={!app.stoppable}
			title={app.stoppable ? "Stop (Esc)" : STOP_RESUMED}
			onmousedown={(event) => event.preventDefault()}
			onclick={() => app.stoppable && app.stop()}
		>
			<span class="square" aria-hidden="true"></span>Stop
		</button>
	{/if}
	{#if !app.busy}
		<!-- A new thread, and the history window where an old one is restored. -->
		<!-- Hermes takes a few seconds to open a new chat: the button says so and waits. -->
		<button
			type="button"
			class="mono item level icon"
			class:waiting={app.clearing}
			disabled={app.clearing}
			title={app.clearing ? "Opening a new chat" : clearKey ? `New chat (${clearKey})` : "New chat"}
			onmousedown={(event) => event.preventDefault()}
			aria-label={app.clearing ? "Please wait" : "New chat"}
			onclick={() => app.clear()}
		>
			{#if app.clearing}Please wait…{:else}<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M6 2v8M2 6h8" /></svg>{/if}
		</button>
		<button type="button" class="mono item level icon" title="Chat history" aria-label="History" onclick={() => shell.openWindow("history")}>
			<svg viewBox="0 0 12 12" aria-hidden="true"><circle cx="6" cy="6" r="4.25" /><path d="M6 3.6V6l1.7 1.1" /></svg>
		</button>
	{/if}
	{#if app.updateReady}
		<button type="button" class="mono item level" title="Install Odysseus {app.updateReady} and restart" onclick={() => shell.updateRestart()}>Restart to update</button>
	{/if}
	<!-- In the bar the word "ctx" gives its room to the message; the tooltip says what it is. -->
	{#if ctx !== null}<span class="mono item" title="Context used">{ctx}%{look === "bar" ? "" : " ctx"}</span>{/if}
</div>

<style>
	.item {
		flex: none;
	}
	/* New chat and History: glyphs, so the message box keeps its room. */
	.icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		padding: 3px 6px;
	}
	.icon.waiting {
		padding: 3px 9px;
		cursor: wait;
		opacity: 0.7;
	}
	.icon svg {
		width: 11px;
		height: 11px;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.4;
		stroke-linecap: round;
	}
	.stop {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		color: var(--text);
	}
	/* Hermes can't stop it (lib/limits.ts): it looks off, and the tooltip says why. */
	.stop.greyed {
		color: var(--faint);
		opacity: 0.55;
		cursor: help;
	}
	.square {
		width: 7px;
		height: 7px;
		border-radius: 1.5px;
		background: currentColor;
	}
	.meta {
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 6px;
		color: var(--faint);
		font-size: 11px;
	}
	/* Soft filled chips, no outline. */
	.level {
		border: 0;
		border-radius: 999px;
		background: rgb(var(--ink) / 0.06);
		color: var(--muted);
		padding: 3px 9px;
		cursor: pointer;
		font-size: 11px;
	}
	/* Off the bar: pills on the dark face, CHIP_H (32 px) tall and rounded by half that. */
	.pills .item,
	.merged {
		display: flex;
		align-items: center;
		height: 32px;
		padding: 0 12px;
		border-radius: 16px;
		background: radial-gradient(ellipse 72% 90% at 50% 20%, var(--face-hi), var(--face-lo));
		animation: float-in 220ms cubic-bezier(0.3, 1.5, 0.5, 1) both;
	}
	.pills .level {
		color: var(--muted);
		transition:
			box-shadow 140ms ease,
			color 140ms ease;
	}
	/* Like the attachments beside it: the pill lights up and its label comes forward. */
	.pills .level:not(:disabled):hover {
		filter: none;
		color: var(--text);
		box-shadow: inset 0 0 0 32px rgb(var(--ink) / 0.07);
	}
	/* All in one pill: the meter, then the level as a soft chip inside it. */
	.merged {
		gap: 8px;
		padding: 0 5px 0 12px;
	}
	.merged .level {
		padding: 2px 8px;
	}
	@keyframes float-in {
		from {
			scale: 0.85;
			translate: 0 5px;
			opacity: 0;
		}
	}
</style>
