<script lang="ts">
	// New chat and History, the context meter and thinking level, with what else is pending: an update to install. In the bar until the message reaches them; then
	// they float off it so the message has the whole bar: as pills of their own in the
	// strip on the pill's far side ("pills"), or, when the pill is against that screen edge, as
	// one pill beside the attachments ("merged").
	import { fly } from "svelte/transition";
	import { backOut, ms } from "../lib/motion.ts";
	import { effectiveBinding } from "../lib/hotkey.ts";
	import { modelName } from "../lib/adminview.ts";
	import { MODEL_PENDING, MODEL_PENDING_HINT, STOP_RESUMED } from "../lib/limits.ts";
	import { shell } from "../lib/shell.ts";
	import type { MainState } from "./state.svelte.ts";

	let { app, look = "bar" }: { app: MainState; look?: "bar" | "pills" | "merged" } = $props();

	// The chip's tooltip names the real keys: the binding with the leader key applied.
	const thinkingKey = $derived(app.settings?.hotkeys.cycleThinking ? effectiveBinding(app.settings.hotkeys.cycleThinking, app.settings.leaderKey) : "");
	const clearKey = $derived(app.settings?.hotkeys.clear ? effectiveBinding(app.settings.hotkeys.clear, app.settings.leaderKey) : "");
	// Only the model, after the provider's name; the whole id is in the tooltip.
	const model = $derived(modelName(app.threadModel));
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
		<button type="button" class="mono item level icon" title={clearKey ? `New chat (${clearKey})` : "New chat"} onmousedown={(event) => event.preventDefault()} aria-label="New chat" onclick={() => app.clear()}>
			<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M6 2v8M2 6h8" /></svg>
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
	{#if model}<span class="mono item model" title="This chat's model: {app.threadModel}">{model}</span>
	{:else if app.thinkingLevel !== null}<span class="item model pending" title={MODEL_PENDING_HINT}>{MODEL_PENDING}</span>{/if}
	{#if app.thinkingLevel !== null}
		<button type="button" class="mono item level" title={thinkingKey ? `Thinking level (${thinkingKey})` : "Thinking level"} onclick={() => app.cycleThinking()}>
			<!-- A new level rolls up into place, with the eyes' perk. -->
			{#key app.thinkingLevel}<span class="word" in:fly={{ y: 6, duration: ms(240), easing: backOut }}>{app.thinkingLevel}</span>{/key}
		</button>
	{/if}
</div>

<style>
	.word {
		display: inline-block;
	}
	.item:not(.model) {
		flex: none;
	}
	/* New chat and History: glyphs, so the message box keeps its room. */
	.icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		padding: 3px 6px;
	}
	.icon svg {
		width: 11px;
		height: 11px;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.4;
		stroke-linecap: round;
	}
	/* A long model id is cut short; the tooltip has all of it. */
	.model {
		flex: 0 1 auto;
		min-width: 0;
		max-width: 96px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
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
	/* Before a new chat's first reply, the model's place says when it shows. */
	.pending {
		font-style: italic;
		max-width: 150px;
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
