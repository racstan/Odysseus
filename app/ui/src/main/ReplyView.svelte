<script lang="ts">
	// The current reply under the bar: tools, streamed markdown, errors, permission prompts.
	import Markdown from "../lib/Markdown.svelte";
	import { pickVariant } from "../lib/eyes/life.ts";
	import Reasoning from "./Reasoning.svelte";
	import Working from "./Working.svelte";
	import type { MainState, Reply } from "./state.svelte.ts";
	import { toolVerb } from "./tools.ts";
	import { offersContinue } from "./unfinished.ts";
	import ContinueOffer from "./ContinueOffer.svelte";

	let { app, reply }: { app: MainState; reply: Reply } = $props();

	// A tool step arrives one of three ways, chosen once per step and never the same as the step before.
	const WAYS = ["a", "b", "c"] as const;
	const ways = new Map<string, (typeof WAYS)[number]>();
	let lastWay: (typeof WAYS)[number] | undefined;
	function toolWay(id: string) {
		let way = ways.get(id);
		if (!way) ways.set(id, (way = lastWay = pickVariant(WAYS, lastWay, Math.random())));
		return way;
	}

	const asking = $derived(reply.permissions?.some((ask) => !ask.decided) ?? false);
	/** "Thinking" with its timer: nothing written yet, nothing asked, no tool running. */
	const runningTool = $derived(reply.tools.find((tool) => tool.ok === null)?.toolCallId);
	const showWorking = $derived(!reply.text && !reply.done && !reply.error && !asking && runningTool === undefined);
	/** A tool is running and nothing waits on the user: the notes time from when this tool started. */
	const toolRunning = $derived(!reply.done && !reply.error && !asking && runningTool !== undefined);
	/** A provider problem: the Hermes card (and its one-time offer) is where to fix it. */
	const fixable = $derived(reply.error?.kind === "auth");

	/** The finished reply as plain words, for screen readers: one announcement, not every delta. */
	const announcement = $derived(
		reply.done && reply.text.trim()
			? `Reply: ${reply.text.replace(/```[\s\S]*?```/g, " (code) ").replace(/[*_`#>\[\]]/g, "").slice(0, 600)}`
			: "",
	);

	/** The first option takes focus so Enter picks it and Esc dismisses, without reaching for the mouse. */
	function focusFirst(node: HTMLElement, first: boolean) {
		if (first) queueMicrotask(() => node.focus());
	}
</script>

<p class="sr-only" aria-live="polite">{announcement}</p>

<div class="reply">
	{#if reply.title}
		<p class="label">{reply.title}</p>
	{/if}

	{#if app.reply?.id === reply.id && app.replyStatus}
		<!-- What the reply is doing on the user's word: stopping, or taking a steer. -->
		<p class="status" role="status"><span class:shimmer={app.replyStatus.endsWith("…")}>{app.replyStatus}</span></p>
	{/if}

	{#each reply.tools as tool (tool.toolCallId)}
		<details class="tool way-{toolWay(tool.toolCallId)}" class:failed={tool.ok === false} class:running={tool.ok === null}>
			<summary title={tool.summary}>
				<span class="verb" class:shimmer={tool.ok === null && !asking}>{toolVerb(tool.name, tool.ok, asking)}</span>
				<span class="arg mono">{tool.summary}</span>
			</summary>
			<pre>{tool.summary}</pre>
		</details>
		{#if tool.image}<img class="shot" src={tool.image} alt="What Hermes saw on the screen" />{/if}
	{/each}

	{#if showWorking}
		<Working label="Thinking" since={reply.startedAt} slow={app.stoppable ? { onstop: () => app.stop(), highest: false } : undefined} />
	{:else if toolRunning}
		<!-- A tool's own verb shimmers; only the waiting notes, timed from when it started. -->
		{#key runningTool}
			<Working quiet slow={app.stoppable ? { onstop: () => app.stop(), highest: false } : undefined} />
		{/key}
	{/if}
	{#if reply.reasoning}
		<Reasoning text={reply.reasoning} live={reply.reasoningLive === true && !reply.done} />
	{/if}

	{#if reply.text}
		<Markdown text={reply.text} />
	{:else if !reply.done && !reply.error && asking}
		<p class="waiting">Waiting for you</p>
	{/if}

	{#if reply.aborted}
		<p class="note">Stopped.</p>
	{/if}

	{#if offersContinue(reply, app.busy) && app.reply?.id === reply.id}
		<ContinueOffer {app} />
	{/if}

	{#if reply.error}
		<div class="error" role="alert">
			<p>{reply.error.message}</p>
			{#if fixable && app.offerOpen}
				<button type="button" class="link" onclick={() => app.summon()}>Use the keys from your own Hermes</button>
			{:else if fixable}
				<button type="button" class="link" onclick={() => app.openSettings()}>Open Settings</button>
			{/if}
		</div>
	{/if}

	{#each reply.permissions ?? [] as ask (ask.requestId)}
		<div class="ask" role="alertdialog" aria-label={ask.title}>
			<p>{ask.title}</p>
			{#if ask.detail}<p class="mono detail">{ask.detail}</p>{/if}
			{#if ask.decided}
				<p class="note">{ask.decided.optionId === null ? "Dismissed." : `${ask.decided.label}.`}</p>
			{:else}
				<div class="choices">
					{#each ask.options as option, i (option.id)}
						<button type="button" class:accept={i === 0 && option.kind === "allow"} use:focusFirst={i === 0} onclick={() => app.decidePermission(ask, option.id)}>{option.label}</button>
					{/each}
				</div>
				<p class="hint">Esc to dismiss</p>
			{/if}
		</div>
	{/each}
</div>

<style>
	.sr-only {
		position: absolute;
		width: 1px;
		height: 1px;
		margin: -1px;
		overflow: hidden;
		clip-path: inset(50%);
		white-space: nowrap;
	}
	.ask {
		display: grid;
		gap: 8px;
		padding: 12px 0 0;
		border-top: 1px solid var(--line);
	}
	.ask p {
		margin: 0;
		font-size: 12px;
		overflow-wrap: anywhere;
	}
	.ask .detail,
	.ask .hint {
		color: var(--faint);
	}
	.choices {
		display: flex;
		gap: 8px;
		flex-wrap: wrap;
	}
	.choices button {
		min-height: 32px;
		padding: 0 12px;
		border-radius: 999px;
		border: 0;
		background: rgb(var(--ink) / 0.08);
		font-size: 12px;
		cursor: pointer;
	}
	.choices .accept {
		background: var(--accent);
		color: var(--on-accent);
		font-weight: 600;
	}
	.reply {
		grid-template-columns: minmax(0, 1fr);
		min-width: 0;
		overflow-wrap: anywhere;
		display: grid;
		gap: 6px;
	}
	.label {
		margin: 0;
		font-size: 12px;
		font-weight: 600;
		color: var(--muted);
	}
	/* A tool call: what it did, then the command in a mono chip. Click for the whole command. */
	.shot {
		display: block;
		max-width: min(320px, 100%);
		height: auto;
		margin: 2px 0 6px;
		border-radius: 8px;
		border: 1px solid rgba(127, 127, 127, 0.3);
	}
	.tool {
		min-width: 0;
		max-width: 100%;
		margin: 0;
		color: var(--muted);
		font-size: 12px;
		white-space: normal;
		overflow-wrap: anywhere;
	}
	.tool summary {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
		padding: 2px 0;
		cursor: pointer;
		list-style: none;
	}
	.tool summary::-webkit-details-marker {
		display: none;
	}
	.verb {
		flex: none;
		font-weight: 600;
	}
	.verb:not(.shimmer) {
		color: var(--text);
	}
	.arg {
		min-width: 0;
		padding: 2px 7px;
		border-radius: 6px;
		background: rgb(var(--ink) / 0.06);
		color: var(--muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.tool[open] .arg {
		display: none;
	}
	.tool pre {
		margin: 4px 0 6px;
		padding: 8px 10px;
		border-radius: 8px;
		background: var(--code-bg);
		font-family: var(--mono);
		font-size: 11px;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.tool.failed .verb {
		color: var(--error);
	}
	.tool.way-a {
		animation: tool-rise 240ms cubic-bezier(0.3, 1.3, 0.5, 1) both;
	}
	.tool.way-b {
		animation: tool-slide 240ms cubic-bezier(0.3, 1.3, 0.5, 1) both;
	}
	.tool.way-c {
		animation: tool-grow 260ms cubic-bezier(0.3, 1.4, 0.5, 1) both;
		transform-origin: 0 50%;
	}
	/* A failed step shakes once, quickly. */
	.tool.failed .verb {
		animation: tool-fail 360ms ease-in-out;
	}
	@keyframes tool-rise {
		from {
			opacity: 0;
			translate: 0 6px;
		}
	}
	@keyframes tool-slide {
		from {
			opacity: 0;
			translate: -10px 0;
		}
	}
	@keyframes tool-grow {
		from {
			opacity: 0;
			scale: 0.9 0.8;
		}
	}
	@keyframes tool-fail {
		25% {
			translate: -3px 0;
		}
		60% {
			translate: 3px 0;
		}
	}
	.status {
		margin: 0;
		font-size: 12px;
		color: var(--muted);
	}
	.waiting,
	.note {
		margin: 0;
		color: var(--muted);
		font-size: 13px;
	}
	.error {
		display: flex;
		gap: 12px;
		align-items: baseline;
		flex-wrap: wrap;
		color: var(--error);
	}
	.error p {
		margin: 0;
	}
	.link {
		padding: 0;
		border: 0;
		background: none;
		color: var(--accent);
		cursor: pointer;
		text-decoration: underline;
		text-underline-offset: 0.2em;
		font-size: 13px;
	}
</style>
