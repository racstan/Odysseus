<script lang="ts">
	import type { SlashCandidate, SlashTrigger } from "./slash.ts";

	let {
		trigger,
		activeIndex,
		maxHeight = 280,
		busy = false,
		onpick,
		onhover,
	}: {
		trigger: SlashTrigger;
		activeIndex: number;
		maxHeight?: number;
		busy?: boolean;
		onpick: (candidate: SlashCandidate) => void;
		onhover: (index: number) => void;
	} = $props();

	let listEl: HTMLDivElement | undefined = $state();
	let rowEls: (HTMLButtonElement | undefined)[] = [];

	$effect(() => {
		const el = rowEls[activeIndex];
		if (!el || !listEl) return;
		el.scrollIntoView({ block: "nearest" });
	});

	function badgeLabel(candidate: SlashCandidate): string | null {
		if (candidate.source === "skill") return "skill";
		if (candidate.source === "plugin") return "plugin";
		if (candidate.source === "user") return "custom";
		return null;
	}

	function aliasHint(candidate: SlashCandidate): string {
		if (candidate.matchedAlias) return `via ${candidate.matchedAlias}`;
		if (candidate.aliases.length > 0) return candidate.aliases.join(", ");
		return "";
	}

	const listMax = $derived(Math.max(120, Math.min(288, maxHeight - 36)));
</script>

<div class="slash-menu">
	<div
		id="slash-menu"
		class="rows"
		style:max-height="{listMax}px"
		role="listbox"
		aria-label="Slash commands"
		bind:this={listEl}
	>
		{#each trigger.candidates as item, i (item.id)}
			{@const active = i === activeIndex}
			{@const dim = busy && !item.busyAllowed}
			{@const badge = badgeLabel(item)}
			{@const aliases = aliasHint(item)}
			<button
				bind:this={rowEls[i]}
				type="button"
				id={item.id}
				class="row"
				class:active
				class:dim
				role="option"
				aria-selected={active}
				onpointerdown={(event) => event.preventDefault()}
				onpointermove={() => {
					if (activeIndex !== i) onhover(i);
				}}
				onclick={() => onpick(item)}
			>
				<span class="top">
					<span class="cmd mono">{item.label}</span>
					{#if aliases}
						<span class="aliases mono">{aliases}</span>
					{/if}
					{#if badge}
						<span class="badge">{badge}</span>
					{/if}
				</span>
				{#if item.description && item.source !== "subcommand"}
					<span class="desc">{item.description}</span>
				{/if}
			</button>
		{/each}
	</div>
	<div class="footer" aria-hidden="true">
		<span><kbd class="mono">Tab</kbd> complete</span>
		<span><kbd class="mono">Enter</kbd> {trigger.bareRuns || trigger.candidates[activeIndex]?.submitOnEnter ? "run" : "select"}</span>
		<span><kbd class="mono">Esc</kbd> close</span>
	</div>
</div>

<style>
	.slash-menu {
		display: flex;
		flex-direction: column;
		padding: 6px;
		gap: 4px;
	}
	.rows {
		display: flex;
		flex-direction: column;
		gap: 1px;
		overflow-y: auto;
		overscroll-behavior: contain;
	}
	.row {
		appearance: none;
		border: 0;
		background: transparent;
		text-align: left;
		display: flex;
		flex-direction: column;
		gap: 1px;
		width: 100%;
		padding: 6px 10px;
		border-radius: 10px;
		cursor: pointer;
		color: var(--text);
		transition: background 90ms ease;
	}
	.row.active {
		background: rgb(var(--ink) / 0.09);
	}
	.row.dim {
		opacity: 0.52;
	}
	.top {
		display: flex;
		align-items: baseline;
		gap: 8px;
		min-width: 0;
	}
	.cmd {
		font-size: 13px;
		font-weight: 550;
		color: var(--text);
		white-space: nowrap;
	}
	.row.active .cmd {
		color: var(--accent);
	}
	.aliases {
		font-size: 11px;
		color: var(--faint);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.badge {
		margin-left: auto;
		flex: none;
		padding: 1px 6px;
		border-radius: 999px;
		background: rgb(var(--ink) / 0.07);
		color: var(--muted);
		font-size: 10.5px;
		line-height: 1.4;
		letter-spacing: 0.01em;
	}
	.desc {
		font-size: 12px;
		line-height: 1.35;
		color: var(--muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.footer {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 4px 10px 2px;
		border-top: 1px solid rgb(var(--ink) / 0.08);
		color: var(--faint);
		font-size: 11px;
	}
	.footer kbd {
		padding: 0 4px;
		border-radius: 4px;
		background: rgb(var(--ink) / 0.07);
		color: var(--muted);
		font-size: 10.5px;
	}
</style>
