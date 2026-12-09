<script lang="ts">
	// What the bar shows instead of the message box while Hermes is not ready (it replaces the old
	// provider onboarding), and the one-time offer to reuse the user's own Hermes model and keys.
	// Key values never reach the UI: the shell copies them.
	import { shell } from "../lib/shell.ts";
	import type { MainState } from "./state.svelte.ts";

	let { app }: { app: MainState } = $props();

	const hermes = $derived(app.hermes);
</script>

<div class="status" role="status">
	{#if hermes?.state === "missing"}
		<h2>Odysseus needs Hermes Agent.</h2>
		<p>Odysseus runs on Hermes Agent, which is not installed yet.</p>
		<div class="actions">
			<button type="button" class="primary" onclick={() => shell.openExternal(hermes.installUrl)}>How to install</button>
			<button type="button" class="secondary" onclick={() => app.restart()}>Check again</button>
		</div>
	{:else if hermes?.state === "starting"}
		<h2>Starting Hermes…</h2>
		{#if hermes.firstRun}
			<p>Setting up Hermes for the first time. This takes a few minutes.</p>
		{/if}
	{:else if hermes?.state === "failed"}
		<h2>Hermes is not running.</h2>
		<p class="bad">{hermes.message}</p>
		<div class="actions">
			<button type="button" class="primary" onclick={() => app.restart()}>Try again</button>
		</div>
	{/if}

	{#if app.offerOpen}
		<div class="offer">
			<h2>Use the model and keys from your own Hermes?</h2>
			<p>Odysseus has its own Hermes home. Copy the model and keys you already set up, so you do not have to enter them again.</p>
			<div class="actions">
				<button type="button" class="primary" disabled={app.offerBusy} onclick={() => app.copyCredentials()}>Copy them</button>
				<button type="button" class="secondary" disabled={app.offerBusy} onclick={() => app.dismissOffer()}>Not now</button>
			</div>
		</div>
	{/if}
</div>

<style>
	.status {
		display: grid;
		gap: 8px;
	}
	h2 {
		margin: 0;
		font-size: 15px;
		font-weight: 600;
	}
	p {
		margin: 0;
		color: var(--muted);
		font-size: 13px;
	}
	.bad {
		color: var(--error);
		overflow-wrap: anywhere;
	}
	.offer {
		display: grid;
		gap: 8px;
	}
	.status > .offer:not(:first-child) {
		margin-top: 6px;
		padding-top: 10px;
		border-top: 1px solid var(--line);
	}
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: 8px;
		margin-top: 2px;
	}
	.primary,
	.secondary {
		height: 32px;
		padding: 0 16px;
		border-radius: 999px;
		cursor: pointer;
	}
	.primary {
		border: 0;
		background: var(--accent);
		color: var(--on-accent);
		font-weight: 600;
	}
	.secondary {
		border: 1px solid var(--line-strong);
		background: none;
	}
	button:disabled {
		opacity: 0.45;
		cursor: default;
	}
</style>
