<script lang="ts">
	// The model ended its turn on a step it never took (unfinished.ts): one click picks it up.
	import type { MainState } from "./state.svelte.ts";

	let { app }: { app: MainState } = $props();
</script>

<p class="unfinished">
	<button type="button" onclick={() => app.continueReply()}>Continue</button>
	<span>It stopped before doing that.</span>
</p>

<style>
	.unfinished {
		display: flex;
		align-items: baseline;
		gap: 8px;
		margin: 8px 0 0;
	}
	button {
		padding: 0;
		border: 0;
		background: none;
		color: var(--accent);
		cursor: pointer;
		text-decoration: underline;
		text-underline-offset: 0.2em;
		font: inherit;
		font-size: 13px;
	}
	span {
		color: var(--muted);
		font-size: 12px;
	}
</style>
