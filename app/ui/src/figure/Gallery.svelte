<script lang="ts">
	import "../lib/theme.css";
	import Eyes from "../lib/eyes/Eyes.svelte";
	import FullBody from "../lib/eyes/FullBody.svelte";
	import HumanHead from "../lib/eyes/HumanHead.svelte";
	import { headGeometry } from "../lib/eyes/headArt.ts";
	import { bodyGeometry, POSE_IDS, type PoseId } from "../lib/eyes/bodyArt.ts";
	import { BUILD_ORDER, BUILD_LABELS, type BuildId, OUTFIT_IDS, OUTFIT_LABELS, type OutfitId, type HeadwearId } from "../lib/appearance.ts";
	import type { EyeState } from "../lib/eyes/look.ts";

	const q = new URLSearchParams(location.search);
	const sheet = q.get("sheet") ?? "poses";
	const H = Number(q.get("h") ?? 300);
	const geo = bodyGeometry(H);
	const FACE: Record<PoseId, EyeState> = { rest: "idle", thinking: "thinking", talking: "happy", waving: "happy" };
	const POSE_LABELS: Record<PoseId, string> = { rest: "Rest", thinking: "Thinking", talking: "Talking / happy", waving: "Waving" };
	const HAT: Record<OutfitId, HeadwearId> = { chiton: "laurel", traveller: "pilos", armour: "helmet" };
	const tint = "#5ef6f0";
</script>

{#snippet figure(build: BuildId, outfit: OutfitId, pose: PoseId, g = geo)}
	<FullBody geo={g} {build} {outfit} {pose} headwear={HAT[outfit]} expression={FACE[pose]} mouth="line">
		{#snippet eyeLayer()}
			<Eyes human expression={FACE[pose]} {tint} eyeSize={g.head.eyeSize} spacing={g.head.spacing} face={false} lashes="none" brows="thick" browColour="#3A2618" mouth="none" nose="none" mustache="none" skin={null} />
		{/snippet}
	</FullBody>
{/snippet}

<main class="sheet">
	{#if sheet === "poses"}
		<h1>Full body: four poses in each outfit (average build)</h1>
		<div class="grid" style:grid-template-columns="repeat(4, auto)">
			{#each OUTFIT_IDS as outfit}
				{#each POSE_IDS as pose}
					<figure>{@render figure("average", outfit, pose)}<figcaption>{OUTFIT_LABELS[outfit]} · {POSE_LABELS[pose]}</figcaption></figure>
				{/each}
			{/each}
		</div>
	{:else if sheet === "builds"}
		<h1>Builds: slim, average, sturdy</h1>
		<div class="grid" style:grid-template-columns="repeat(3, auto)">
			{#each OUTFIT_IDS as outfit, i}
				{#each BUILD_ORDER as build}
					<figure>{@render figure(build, outfit, (["rest", "waving", "talking"] as const)[i])}<figcaption>{BUILD_LABELS[build]} · {OUTFIT_LABELS[outfit]}</figcaption></figure>
				{/each}
			{/each}
		</div>
	{:else}
		{@const hg = headGeometry(H * 0.55)}
		<h1>Avatar style: eyes only, head only, full body</h1>
		<div class="grid styles" style:grid-template-columns="repeat(3, auto)">
			<figure>
				<div class="slot" style:height="{H}px">
					<Eyes human expression="idle" {tint} eyeSize={H * 0.13} spacing={H * 0.24} face={false} lashes="none" brows="thick" browColour="#3A2618" mouth="none" nose="none" mustache="none" skin={null} />
				</div>
				<figcaption>Eyes only</figcaption>
			</figure>
			<figure>
				<div class="slot" style:height="{H}px">
					<HumanHead geo={hg} headwear="helmet" expression="happy">
						{#snippet eyeLayer()}
							<Eyes human expression="happy" {tint} eyeSize={hg.eyeSize} spacing={hg.spacing} face={false} lashes="none" brows="thick" browColour="#3A2618" mouth="none" nose="none" mustache="none" skin={null} />
						{/snippet}
					</HumanHead>
				</div>
				<figcaption>Head only (today's default)</figcaption>
			</figure>
			<figure>{@render figure("average", "armour", "waving")}<figcaption>Full body</figcaption></figure>
		</div>
	{/if}
</main>

<style>
	:global(body) {
		margin: 0;
		min-height: 100vh;
		background: linear-gradient(160deg, #e9eef3, #cfd8e2);
		font-family: "Segoe UI", system-ui, sans-serif;
		color: #2b2f36;
	}
	.sheet {
		display: inline-block;
		background: linear-gradient(160deg, #e9eef3, #cfd8e2);
		padding: 24px 32px 32px;
	}
	h1 {
		font-size: 22px;
		font-weight: 600;
		margin: 0 0 16px;
	}
	.grid {
		display: grid;
		gap: 18px 28px;
		align-items: end;
	}
	figure {
		margin: 0;
		display: grid;
		justify-items: center;
		gap: 8px;
		padding: 12px 10px 10px;
		border-radius: 14px;
		background: rgb(255 255 255 / 0.45);
	}
	figcaption {
		font-size: 14px;
		color: #4b5260;
	}
	.slot {
		display: grid;
		place-items: center;
		min-width: 220px;
	}
</style>
