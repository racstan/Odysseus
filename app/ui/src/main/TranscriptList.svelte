<script lang="ts">
	// The whole thread (Ctrl+J). Tool calls are collapsed rows.
	import type { TranscriptItem } from "../lib/protocol.ts";
	import { follow } from "../lib/follow.ts";
	import Markdown from "../lib/Markdown.svelte";
	import ReplyView from "./ReplyView.svelte";
	import ContinueOffer from "./ContinueOffer.svelte";
	import { offersContinue } from "./unfinished.ts";
	import type { MainState } from "./state.svelte.ts";

	/** `embedded`: rows only, inside someone else's scroll box (the reply bubble's way back). */
	let { app, items, live = true, embedded = false }: { app?: MainState; items: TranscriptItem[]; live?: boolean; embedded?: boolean } = $props();

	const showLive = $derived(live && app?.reply && app.reply.kind === "prompt" && !app.reply.done);
	/** The last reply, now a thread row, stopped on a promise: Continue under it (unfinished.ts). */
	const offer = $derived(live && !embedded && !!app?.reply && offersContinue(app.reply, app.busy) && items.at(-1)?.kind === "assistant");
</script>

<!-- It follows the newest message while scrolled to the bottom (lib/follow.ts). -->
<!-- Keyboard users need to focus this scroll region to read older messages. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="list" class:embedded use:follow={!embedded} tabindex={embedded ? undefined : 0} role={embedded ? undefined : "region"} aria-label={embedded ? undefined : "Conversation"}>
	{#if items.length === 0 && !showLive && !embedded}
		<p class="empty">Nothing here yet.</p>
	{/if}
	{#each items as item (item.id)}
		{#if item.kind === "user"}
			<div class="user">
				<p>{item.text}</p>
				{#if item.steered}<span class="meta">Steered</span>{/if}
				{#if item.images > 0}<span class="meta">{item.images === 1 ? "1 image" : `${item.images} images`}</span>{/if}
			</div>
		{:else if item.kind === "assistant"}
			<div class="assistant">
				<Markdown text={item.text} />
				{#if item.aborted}<p class="meta">Stopped.</p>{/if}
			</div>
		{:else if item.kind === "tool"}
			<details class="row tool">
				<summary class:failed={item.ok === false} title={item.summary}>
					<span class="verb">{item.ok === false ? "Failed" : "Ran"} {item.name}</span>
					<span class="arg mono">{item.summary}</span>
				</summary>
				{#if item.detail}<pre>{item.detail}</pre>{/if}
			</details>
		{:else if item.kind === "error"}
			<p class="error" role="alert">{item.message}</p>
		{:else if item.kind === "notice"}
			<p class="note">{item.text}</p>
		{/if}
	{/each}
	{#if showLive && app?.reply}
		<div class="assistant"><ReplyView {app} reply={app.reply} /></div>
	{:else if offer && app}
		<ContinueOffer {app} />
	{/if}
</div>

<style>
	.list {
		display: flex;
		flex-direction: column;
		gap: 12px;
		height: 100%;
		overflow-y: auto;
		padding: 16px 20px 20px;
	}
	.list.embedded {
		height: auto;
		overflow: visible;
		padding: 0;
	}
	.empty {
		margin: auto;
		color: var(--faint);
	}
	/* What you said: a filled bubble on the right, no outline. */
	.user {
		align-self: flex-end;
		max-width: 85%;
		display: grid;
		gap: 2px;
		padding: 7px 12px;
		border-radius: 14px;
		background: rgb(var(--ink) / 0.07);
	}
	.user p {
		margin: 0;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.assistant {
		overflow-wrap: anywhere;
	}
	.meta,
	.note {
		margin: 0;
		font-size: 12px;
		color: var(--muted);
	}
	.row summary {
		cursor: pointer;
		color: var(--muted);
		font-size: 12px;
		white-space: normal;
		overflow-wrap: anywhere;
	}
	/* A tool call: what it did, then the command in a mono chip (ReplyView has the same). */
	.tool summary {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
		list-style: none;
	}
	.tool summary::-webkit-details-marker {
		display: none;
	}
	.verb {
		flex: none;
		font-weight: 600;
		color: var(--text);
	}
	.failed .verb {
		color: var(--error);
	}
	.arg {
		min-width: 0;
		padding: 2px 7px;
		border-radius: 6px;
		background: rgb(var(--ink) / 0.06);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.row pre {
		margin: 6px 0 0;
		padding: 8px 10px;
		max-height: 200px;
		overflow: auto;
		font-family: var(--mono);
		font-size: 11px;
		background: var(--code-bg);
		border-radius: 8px;
		color: var(--muted);
	}
	.error {
		margin: 0;
		color: var(--error);
	}
</style>
