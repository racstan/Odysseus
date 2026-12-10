<script lang="ts">
	// The cute human head (Settings > Appearance > Avatar: Head; headArt.ts). The face, hair, beard
	// and headwear are drawn here; the eyes and brows come in as `eyes` (Eyes.svelte, human mode) and
	// the mouth is Mouth.svelte in a soft lip colour, so the eye engine drives the blink, the gaze
	// and every look's mouth. Each part has its own switch.
	import type { Snippet } from "svelte";
	import { type HeadwearId, HEAD_SKIN, mix, type MouthId } from "../appearance.ts";
	import Mouth from "./Mouth.svelte";
	import type { EyeState } from "./look.ts";
	import { BLUSH, beardPuffs, CHIN, curlMark, EAR_FOLDS, EARS, FACE, hairFor, HEAD_INK, HEAD_VIEW, type headGeometry, HELMET, laurelWreath, MUSTACHE, NOSE, PILOS, type Puff } from "./headArt.ts";

	let {
		geo,
		headwear,
		hair = true,
		beard = true,
		mustache = true,
		blush = true,
		skin = null,
		mouth = "line",
		expression = "idle",
		animate = false,
		reduceMotion = false,
		working = false,
		shimmer = 0,
		eyeLayer,
	}: {
		geo: ReturnType<typeof headGeometry>;
		headwear: HeadwearId;
		hair?: boolean;
		beard?: boolean;
		mustache?: boolean;
		blush?: boolean;
		/** `#RRGGBB`, or `null` for the head's own warm tan. */
		skin?: string | null;
		mouth?: MouthId;
		expression?: EyeState;
		animate?: boolean;
		reduceMotion?: boolean;
		/** Hermes is working: the helmet's crest sways. */
		working?: boolean;
		/** Counts up when a task finishes: the headwear glints once each time. */
		shimmer?: number;
		/** The eyes and brows, drawn over the face at `geo.eyes`. */
		eyeLayer?: Snippet;
	} = $props();

	const uid = $props.id();
	const L = HEAD_INK.line;
	const view = `${HEAD_VIEW.x} ${HEAD_VIEW.y} ${HEAD_VIEW.w} ${HEAD_VIEW.h}`;
	const tone = $derived(skin ?? HEAD_SKIN);
	const skinHi = $derived(mix(tone, "#FFFFFF", 0.22));
	const skinLo = $derived(mix(tone, "#000000", 0.16));
	const fold = $derived(mix(tone, "#000000", 0.2));
	const curls = $derived(hairFor(headwear));
	const beardArt = beardPuffs();
	const wreath = laurelWreath();
	const LIPS = "#C9666C";

	// The Mouth component sizes itself from an eye size and sits `mTop` below its box's top: put
	// its middle on the face's mouth spot.
	const mE = $derived(geo.mouthEye);
	const mouthTop = $derived(geo.mouth.y - (mE * 1.4 + (24 * 0.042 * mE) / 3));

	let glint: SVGGeometryElement | undefined = $state();
	$effect(() => {
		if (shimmer <= 0 || reduceMotion || !glint) return;
		glint.animate(
			[
				{ opacity: 0.75, strokeWidth: "4.2px" },
				{ opacity: 1, strokeWidth: "6.5px", offset: 0.35 },
				{ opacity: 0.75, strokeWidth: "4.2px" },
			],
			{ duration: 900, easing: "ease-in-out" },
		);
	});
</script>

{#snippet cloud(puffs: Puff[], fill: string, w = 2.2)}
	{#each puffs as p}<circle cx={p.x} cy={p.y} r={p.r + w / 2} fill={L} />{/each}
	{#each puffs as p}<circle cx={p.x} cy={p.y} r={p.r} {fill} />{/each}
{/snippet}

<div class="human" style:width="{geo.width}px" style:height="{geo.height}px" aria-hidden="true">
	<svg class="layer" viewBox={view} width={geo.width} height={geo.height}>
		<defs>
			<radialGradient id="{uid}-skin" cx="0.45" cy="0.4" r="0.7">
				<stop offset="0" stop-color={skinHi} />
				<stop offset="0.7" stop-color={tone} />
				<stop offset="1" stop-color={skinLo} />
			</radialGradient>
		</defs>
		{#if hair}
			{@render cloud(curls.back, HEAD_INK.hair)}
			{#each curls.back.slice(0, 7) as p}<path d={curlMark(p)} fill="none" stroke={HEAD_INK.curl} stroke-width="1.2" stroke-linecap="round" />{/each}
		{/if}
		{#each EARS as e}<circle cx={e.x} cy={e.y} r={e.r} fill={tone} stroke={L} stroke-width="2.2" />{/each}
		{#each EAR_FOLDS as d}<path {d} fill="none" stroke={fold} stroke-width="1.5" stroke-linecap="round" />{/each}
		<path d={FACE} fill="url(#{uid}-skin)" stroke={L} stroke-width="2.4" />
		{#if hair && curls.front.length}
			{@render cloud(curls.front, HEAD_INK.hair)}
			{#each curls.front as p}<path d={curlMark(p)} fill="none" stroke={HEAD_INK.curl} stroke-width="1.2" stroke-linecap="round" />{/each}
		{/if}
		{#if blush}
			{#each BLUSH as b}<ellipse cx={b.x} cy={b.y} rx={b.r} ry={b.r * 0.6} fill="#F07D75" opacity="0.42" />{/each}
		{/if}
		<path d={NOSE} fill="none" stroke={fold} stroke-width="2" stroke-linecap="round" />
		{#if beard}
			{@render cloud(beardArt.puffs, HEAD_INK.hair)}
			{#each beardArt.curls as p}<path d={curlMark(p)} fill="none" stroke={HEAD_INK.curl} stroke-width="1.2" stroke-linecap="round" />{/each}
			<ellipse cx={CHIN.x} cy={CHIN.y} rx={CHIN.rx} ry={CHIN.ry} fill={tone} />
		{/if}
	</svg>

	{#if mouth !== "none"}
		<div class="mouth-slot" style:left="{geo.mouth.x}px" style:top="{mouthTop}px">
			<Mouth {mouth} nose="none" {expression} colour={LIPS} eyeSize={mE} width={0} {animate} {reduceMotion} />
		</div>
	{/if}

	{#if mustache}
		<svg class="layer" viewBox={view} width={geo.width} height={geo.height}>
			<path d={MUSTACHE} fill={HEAD_INK.hair} stroke={L} stroke-width="1.6" stroke-linejoin="round" />
		</svg>
	{/if}

	<div class="eyes-slot" style:left="{geo.eyes.x}px" style:top="{geo.eyes.y}px">
		{@render eyeLayer?.()}
	</div>

	{#if headwear !== "none"}
		<svg class="layer" viewBox={view} width={geo.width} height={geo.height}>
			<defs>
				<linearGradient id="{uid}-bronze" x1="0.15" y1="0" x2="0.85" y2="1">
					<stop offset="0" stop-color="#FFE29A" />
					<stop offset="0.5" stop-color="#E9AE4E" />
					<stop offset="1" stop-color="#B9772C" />
				</linearGradient>
				<linearGradient id="{uid}-felt" x1="0" y1="0" x2="1" y2="0.4">
					<stop offset="0" stop-color="#E2BE86" />
					<stop offset="0.6" stop-color="#C79A5E" />
					<stop offset="1" stop-color="#A27840" />
				</linearGradient>
				<linearGradient id="{uid}-gold" x1="0" y1="0" x2="1" y2="1">
					<stop offset="0" stop-color="#FFF0B0" />
					<stop offset="0.5" stop-color="#F2C553" />
					<stop offset="1" stop-color="#C58E26" />
				</linearGradient>
			</defs>
			{#if headwear === "helmet"}
				<g class="crest" class:sway={working && animate && !reduceMotion}>
					{@render cloud(HELMET.crest, "#E2483E")}
					{#each HELMET.crest.slice(0, 3) as p}<path d={curlMark(p)} fill="none" stroke="#F57A6E" stroke-width="1.2" stroke-linecap="round" />{/each}
				</g>
				<path d={HELMET.holder} fill="url(#{uid}-bronze)" stroke={L} stroke-width="1.8" stroke-linejoin="round" />
				<path d={HELMET.shell} fill="url(#{uid}-bronze)" stroke={L} stroke-width="2.6" stroke-linejoin="round" />
				<path d={HELMET.groove} fill="none" stroke="#B9772C" stroke-width="1.6" stroke-linecap="round" opacity="0.85" />
				<path bind:this={glint} d={HELMET.shine} fill="none" stroke="#FFFBE6" stroke-width="4.2" stroke-linecap="round" opacity="0.75" />
				<circle cx="80" cy="22" r="2.4" fill="#FFFBE6" opacity="0.7" />
				{#each HELMET.rivets as p}<circle cx={p.x} cy={p.y} r={p.r} fill="#B9772C" />{/each}
			{:else if headwear === "pilos"}
				<path d={PILOS.cone} fill="url(#{uid}-felt)" stroke={L} stroke-width="2.6" stroke-linejoin="round" />
				<path bind:this={glint} d={PILOS.shine} fill="none" stroke="#FFF4DC" stroke-width="3.6" stroke-linecap="round" opacity="0.6" />
				<path d={PILOS.band} fill="#A97B45" stroke={L} stroke-width="2.4" stroke-linejoin="round" />
				<path d={PILOS.seam} fill="none" stroke="#D9B07A" stroke-width="1.5" stroke-linecap="round" opacity="0.9" />
			{:else if headwear === "laurel"}
				{#each [false, true] as flip}
					<g transform={flip ? "translate(120 0) scale(-1 1)" : undefined}>
						{#each wreath.stems as d}<path {d} fill="none" stroke={L} stroke-width="2" stroke-linecap="round" />{/each}
						{#each wreath.leaves as d}<path {d} fill="url(#{uid}-gold)" stroke={L} stroke-width="1.3" stroke-linejoin="round" />{/each}
					</g>
				{/each}
				<circle bind:this={glint} cx={wreath.berry.x} cy={wreath.berry.y} r={wreath.berry.r} fill="url(#{uid}-gold)" stroke={L} stroke-width="1.3" />
			{/if}
		</svg>
	{/if}
</div>

<style>
	.human {
		position: relative;
		pointer-events: none;
	}
	.layer {
		position: absolute;
		inset: 0;
		overflow: visible;
	}
	.mouth-slot,
	.eyes-slot {
		position: absolute;
		width: 0;
		height: 0;
	}
	.eyes-slot {
		width: auto;
		height: auto;
	}
	/* Lips, not a glow. */
	.mouth-slot :global(.mouth) {
		filter: none;
	}
	.crest {
		transform-box: view-box;
		transform-origin: 60px 12px;
	}
	.crest.sway {
		animation: sway 1.6s ease-in-out infinite;
	}
	@keyframes sway {
		0%,
		100% {
			rotate: -4deg;
		}
		50% {
			rotate: 4deg;
		}
	}
</style>
