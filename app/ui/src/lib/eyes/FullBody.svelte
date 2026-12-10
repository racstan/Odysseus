<script lang="ts">
	// The cute full-body figure (Avatar style: Full body; bodyArt.ts): the human head on a short,
	// soft body in one of three builds and outfits, in a pose. Three layers: the body behind the
	// head, the head (HumanHead.svelte, with its own switches and the eye engine's eyes), and any
	// arm that comes in front of the face (a hand at the chin, a wave).
	import type { Snippet } from "svelte";
	import { type BuildId, type HeadwearId, HEAD_SKIN, mix, type MouthId, type OutfitId } from "../appearance.ts";
	import type { EyeState } from "./look.ts";
	import HumanHead from "./HumanHead.svelte";
	import { HEAD_INK, type Puff } from "./headArt.ts";
	import { type Arm, along, BODY_VIEW, bodyFor, type bodyGeometry, limbPath, type PoseId } from "./bodyArt.ts";

	let {
		geo,
		build = "average",
		outfit = "chiton",
		pose = "rest",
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
		geo: ReturnType<typeof bodyGeometry>;
		build?: BuildId;
		outfit?: OutfitId;
		pose?: PoseId;
		headwear: HeadwearId;
		hair?: boolean;
		beard?: boolean;
		mustache?: boolean;
		blush?: boolean;
		skin?: string | null;
		mouth?: MouthId;
		expression?: EyeState;
		animate?: boolean;
		reduceMotion?: boolean;
		working?: boolean;
		shimmer?: number;
		eyeLayer?: Snippet;
	} = $props();

	const uid = $props.id();
	const L = HEAD_INK.line;
	const view = `${BODY_VIEW.x} ${BODY_VIEW.y} ${BODY_VIEW.w} ${BODY_VIEW.h}`;
	const tone = $derived(skin ?? HEAD_SKIN);
	const skinLo = $derived(mix(tone, "#000000", 0.16));
	const body = $derived(bodyFor(build, pose));

	const OUTFITS: Record<OutfitId, { tunic: string; shade: string; sleeve: string; belt: string; trim: string; cape: string | null }> = {
		chiton: { tunic: "#F8F1E4", shade: "#E4D7C0", sleeve: "#F8F1E4", belt: "#8A5A36", trim: "#E9AE4E", cape: "#D9483F" },
		traveller: { tunic: "#5F93AE", shade: "#4C7A92", sleeve: "#5F93AE", belt: "#C79A5E", trim: "#E2BE86", cape: null },
		armour: { tunic: "#F8F1E4", shade: "#E4D7C0", sleeve: "#F8F1E4", belt: "#8A5A36", trim: "#E9AE4E", cape: "#D9483F" },
	};
	const fit = $derived(OUTFITS[outfit]);

	// A new pose lands with a little squash and stretch from the feet, which also hides the arms
	// jumping to their new places.
	let root: HTMLDivElement | undefined = $state();
	let lastPose: PoseId | null = null;
	$effect(() => {
		const now = pose;
		const from = lastPose;
		lastPose = now;
		if (from === null || from === now || !animate || reduceMotion || !root) return;
		root.animate(
			[
				{ scale: "1.05 0.94" },
				{ scale: "0.98 1.03", offset: 0.45 },
				{ scale: "1 1" },
			],
			{ duration: 320, easing: "cubic-bezier(0.3, 0.7, 0.4, 1)" },
		);
	});

	/** A hand: a soft mitten, its thumb toward `turn`; an open hand fans three fingers out. */
	function handPuffs(a: Arm, r: number): Puff[] {
		const t = ((a.turn + 90) * Math.PI) / 180;
		const out: Puff[] = [{ x: a.hand.x, y: a.hand.y, r }];
		out.push({ x: a.hand.x + Math.cos(t) * r * 0.85, y: a.hand.y + Math.sin(t) * r * 0.85, r: r * 0.42 });
		if (a.open) {
			const dir = Math.atan2(a.hand.y - a.elbow.y, a.hand.x - a.elbow.x);
			for (const k of [-0.55, 0, 0.55]) out.push({ x: a.hand.x + Math.cos(dir + k) * r * 0.9, y: a.hand.y + Math.sin(dir + k) * r * 0.9, r: r * 0.42 });
		}
		return out;
	}
</script>

{#snippet cloud(puffs: Puff[], fill: string, w = 2.2)}
	{#each puffs as p}<circle cx={p.x} cy={p.y} r={p.r + w / 2} fill={L} />{/each}
	{#each puffs as p}<circle cx={p.x} cy={p.y} r={p.r - w / 2} fill={fill} />{/each}
{/snippet}

{#snippet arm(a: Arm, i: number)}
	{@const w = body.build.arm}
	{@const d = limbPath(a.shoulder, a.elbow, a.hand)}
	<g class="arm arm-{i}" style:transform-origin="{a.shoulder.x}px {a.shoulder.y}px">
	<path {d} fill="none" stroke={L} stroke-width={w + 4.4} stroke-linecap="round" stroke-linejoin="round" />
	<path {d} fill="none" stroke={tone} stroke-width={w} stroke-linecap="round" stroke-linejoin="round" />
	{@render cloud(handPuffs(a, w * 0.7), tone)}
	</g>
{/snippet}

<!-- A round cap sleeve over the shoulder, pointing down the upper arm. -->
{#snippet cap(a: Arm)}
	{@const w = body.build.arm}
	{@const at = along(a.shoulder, a.elbow, 0.12)}
	<ellipse cx={at.x} cy={at.y} rx={w * 0.78} ry={w * 0.92} transform="rotate({(Math.atan2(a.elbow.y - a.shoulder.y, a.elbow.x - a.shoulder.x) * 180) / Math.PI - 90} {at.x} {at.y})" fill={fit.sleeve} stroke={L} stroke-width="2.2" />
{/snippet}

<div bind:this={root} class="figure pose-{pose}" class:moving={animate && !reduceMotion} style:width="{geo.width}px" style:height="{geo.height}px">
	<svg class="layer" viewBox={view} width={geo.width} height={geo.height}>
		<defs>
			<linearGradient id="{uid}-bronze" x1="0.15" y1="0" x2="0.85" y2="1">
				<stop offset="0" stop-color="#FFE29A" />
				<stop offset="0.5" stop-color="#E9AE4E" />
				<stop offset="1" stop-color="#B9772C" />
			</linearGradient>
			<linearGradient id="{uid}-cloth" x1="0" y1="0" x2="0.4" y2="1">
				<stop offset="0" stop-color={fit.tunic} />
				<stop offset="1" stop-color={fit.shade} />
			</linearGradient>
			<clipPath id="{uid}-torso"><path d={body.torso} /></clipPath>
		</defs>

		{#if fit.cape}
			<path d={body.cape} fill={fit.cape} stroke={L} stroke-width="2.4" stroke-linejoin="round" />
			<path d={body.cape} fill="none" stroke={mix(fit.cape, "#000000", 0.22)} stroke-width="1.4" opacity="0.5" transform="translate(0 -3) scale(1 0.985)" />
		{/if}

		{#each body.legs as leg}
			<path d="M {leg.hip.x} {leg.hip.y} L {leg.ankle.x} {leg.ankle.y}" fill="none" stroke={L} stroke-width={body.build.leg + 4.4} stroke-linecap="round" />
			<path d="M {leg.hip.x} {leg.hip.y} L {leg.ankle.x} {leg.ankle.y}" fill="none" stroke={tone} stroke-width={body.build.leg} stroke-linecap="round" />
			<path d="M {leg.ankle.x - body.build.leg / 2} {leg.ankle.y - 5} L {leg.ankle.x + body.build.leg / 2} {leg.ankle.y - 8}" stroke="#8A5A36" stroke-width="2" stroke-linecap="round" />
			<ellipse cx={leg.foot.x} cy={leg.foot.y} rx={body.build.leg * 0.78} ry="5.2" fill="#8A5A36" stroke={L} stroke-width="2.2" />
		{/each}

		<rect x={body.neck.x} y={body.neck.y} width={body.neck.w} height={body.neck.h} rx="4" fill={skinLo} stroke={L} stroke-width="2.2" />

		{#each body.arms as a, i}{#if a.layer === 0}{@render arm(a, i)}{/if}{/each}

		<path d={body.torso} fill="url(#{uid}-cloth)" stroke={L} stroke-width="2.6" stroke-linejoin="round" />
		<g clip-path="url(#{uid}-torso)">
			<path d={body.hemLine} fill="none" stroke={fit.trim} stroke-width="4" stroke-linecap="round" />
			{#if outfit === "armour"}
				{#each body.strips as d}<path {d} fill="#C2483F" stroke={L} stroke-width="1.6" stroke-linejoin="round" />{/each}
			{/if}
		</g>
		{#if outfit === "armour"}
			<path d={body.cuirass} fill="url(#{uid}-bronze)" stroke={L} stroke-width="2.4" stroke-linejoin="round" />
			{#each body.plates as d}<path {d} fill="none" stroke="#B9772C" stroke-width="1.8" stroke-linecap="round" />{/each}
			<path d="M {60 - body.build.shoulder + 9} {128} Q {60 - body.build.shoulder + 14} {124} {60 - body.build.shoulder + 22} {124}" fill="none" stroke="#FFFBE6" stroke-width="3" stroke-linecap="round" opacity="0.7" />
		{:else}
			<path d={body.belt} fill="none" stroke={L} stroke-width="8.4" stroke-linecap="round" />
			<path d={body.belt} fill="none" stroke={fit.belt} stroke-width="5.4" stroke-linecap="round" />
			<circle cx="60" cy={171} r="3.4" fill={fit.trim} stroke={L} stroke-width="1.4" />
		{/if}
		{#each body.arms as a, i}{#if a.layer === 1}{@render arm(a, i)}{/if}{/each}
		{#each body.arms as a}{#if a.layer < 2}{@render cap(a)}{/if}{/each}
		{#if outfit === "traveller"}
			<path d={body.cloak} fill="#9A6A3E" stroke={L} stroke-width="2.4" stroke-linejoin="round" />
			<circle cx="60" cy={126} r="3" fill="#E2BE86" stroke={L} stroke-width="1.3" />
		{:else if fit.cape}
			<circle cx={60 + body.build.shoulder - 9} cy={127} r="3.6" fill="#F2C553" stroke={L} stroke-width="1.4" />
		{/if}
	</svg>

	<div class="head-slot" style:left="{geo.headAt.x}px" style:top="{geo.headAt.y}px">
		<HumanHead geo={geo.head} {headwear} {hair} {beard} {mustache} {blush} {skin} {mouth} {expression} {animate} {reduceMotion} {working} {shimmer} {eyeLayer} />
	</div>

	{#if body.arms.some((a) => a.layer === 2)}
		<svg class="layer" viewBox={view} width={geo.width} height={geo.height}>
			{#each body.arms as a, i}{#if a.layer === 2}{@render arm(a, i)}{@render cap(a)}{/if}{/each}
		</svg>
	{/if}
</div>

<style>
	.figure {
		position: relative;
		pointer-events: none;
		transform-origin: 50% 100%;
	}
	/* Alive: a slow breath from the feet; a wave swings the raised arm from the shoulder; talking
	   bobs both open arms; thinking taps the chin. None under reduced motion. */
	.moving {
		animation: breathe 3.6s ease-in-out infinite;
	}
	.arm {
		transform-box: view-box;
	}
	.moving.pose-waving .arm-1 {
		animation: wave 0.9s ease-in-out infinite;
	}
	.moving.pose-talking .arm-0 {
		animation: chat-l 1.4s ease-in-out infinite;
	}
	.moving.pose-talking .arm-1 {
		animation: chat-r 1.4s ease-in-out infinite;
	}
	.moving.pose-thinking .arm-1 {
		animation: tap 2.2s ease-in-out infinite;
	}
	@keyframes breathe {
		0%,
		100% {
			scale: 1 1;
		}
		50% {
			scale: 1.008 1.016;
		}
	}
	@keyframes wave {
		0%,
		100% {
			rotate: -7deg;
		}
		50% {
			rotate: 9deg;
		}
	}
	@keyframes chat-l {
		0%,
		100% {
			rotate: 0deg;
		}
		50% {
			rotate: 7deg;
		}
	}
	@keyframes chat-r {
		0%,
		100% {
			rotate: 0deg;
		}
		50% {
			rotate: -7deg;
		}
	}
	@keyframes tap {
		0%,
		70%,
		100% {
			rotate: 0deg;
		}
		80% {
			rotate: -3deg;
		}
		90% {
			rotate: 1deg;
		}
	}
	.layer {
		position: absolute;
		inset: 0;
		overflow: visible;
	}
	.head-slot {
		position: absolute;
	}
</style>
