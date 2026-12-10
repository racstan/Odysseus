<script lang="ts">
	// Headwear (SPEC §4, Appearance): the bronze Greek helmet with its red horsehair crest, or a
	// laurel wreath. Put it inside a positioned box the size of the pill, like Hair.svelte: it is
	// laid over the pill in the same hair-box units and drawn over the hair. `working`: the crest
	// sways a little while Hermes works. `shimmer`: bumped when a task finishes, a gold glint runs
	// across it once. Both are CSS animations, so the reduced-motion rule in theme.css stops them.
	import type { HeadwearId } from "../appearance.ts";
	import { HAIR_BOX, HAIR_VIEW, headwearShapes } from "./addons.ts";

	let { kind, pillW, working = false, shimmer = 0 }: { kind: HeadwearId; pillW: number; working?: boolean; shimmer?: number } = $props();

	const uid = $props.id();
	const shapes = $derived(headwearShapes(kind));
	const scale = $derived(pillW / HAIR_VIEW.w);
	const box = $derived({ width: HAIR_BOX.w * scale, height: HAIR_BOX.h * scale, left: HAIR_BOX.x * scale, top: -HAIR_VIEW.top * scale });
	// Every path the glint lights, as one mask.
	const solid = $derived([...shapes.shell, ...(shapes.crest ? [shapes.crest.hair, shapes.crest.holder] : []), ...shapes.leaves]);
</script>

{#if kind !== "none"}
	<svg
		class="headwear"
		viewBox="{HAIR_BOX.x} 0 {HAIR_BOX.w} {HAIR_BOX.h}"
		width={box.width}
		height={box.height}
		style:left="{box.left}px"
		style:top="{box.top}px"
		aria-hidden="true"
	>
		<defs>
			<!-- Polished bronze: warm light on top, deep at the guards. -->
			<linearGradient id="{uid}-bronze" gradientUnits="userSpaceOnUse" x1="0" y1="12" x2="0" y2="88">
				<stop offset="0" stop-color="#F2CD82" />
				<stop offset="0.4" stop-color="#C58E40" />
				<stop offset="1" stop-color="#7A4C1C" />
			</linearGradient>
			<linearGradient id="{uid}-crest" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="34">
				<stop offset="0" stop-color="#E2583E" />
				<stop offset="1" stop-color="#8C1C19" />
			</linearGradient>
			<linearGradient id="{uid}-leaf" gradientUnits="userSpaceOnUse" x1="0" y1="26" x2="0" y2="60">
				<stop offset="0" stop-color="#8DB653" />
				<stop offset="1" stop-color="#4E7A2B" />
			</linearGradient>
			<!-- The glint: a soft gold band that sweeps left to right, clipped to the headwear. -->
			<linearGradient id="{uid}-glint" x1="0" y1="0" x2="1" y2="0.35">
				<stop offset="0.35" stop-color="#FFE9A8" stop-opacity="0" />
				<stop offset="0.5" stop-color="#FFF3C9" stop-opacity="0.9" />
				<stop offset="0.65" stop-color="#FFE9A8" stop-opacity="0" />
			</linearGradient>
			<clipPath id="{uid}-clip">
				{#each solid as d}<path {d} />{/each}
			</clipPath>
		</defs>
		{#each shapes.stems as d}
			<path {d} fill="none" stroke="#5B4A1E" stroke-width="1.3" stroke-linecap="round" />
		{/each}
		{#each shapes.leaves as d}
			<path {d} fill="url(#{uid}-leaf)" stroke="rgb(40 60 20 / 0.55)" stroke-width="0.35" stroke-linejoin="round" />
		{/each}
		{#each shapes.veins as d}
			<path {d} fill="none" stroke="#D9E8B0" stroke-width="0.4" stroke-linecap="round" opacity="0.6" />
		{/each}
		{#if shapes.crest}
			<g class="crest" class:sway={working}>
				<path d={shapes.crest.hair} fill="url(#{uid}-crest)" stroke="rgb(80 12 10 / 0.6)" stroke-width="0.5" stroke-linejoin="round" />
				{#each shapes.crest.strands as d}
					<path {d} fill="none" stroke="#6A1310" stroke-width="0.7" stroke-linecap="round" opacity="0.7" />
				{/each}
				<path d={shapes.crest.holder} fill="url(#{uid}-bronze)" stroke="rgb(60 34 10 / 0.6)" stroke-width="0.4" />
			</g>
		{/if}
		{#each shapes.shell as d}
			<path {d} fill="url(#{uid}-bronze)" stroke="rgb(60 34 10 / 0.7)" stroke-width="0.6" stroke-linejoin="round" />
		{/each}
		{#each shapes.trim as d}
			<path {d} fill="none" stroke="#6B4316" stroke-width="0.8" stroke-linecap="round" opacity="0.75" />
		{/each}
		{#each shapes.dots as d}
			<path {d} fill="#FBE3A6" stroke="#6B4316" stroke-width="0.3" />
		{/each}
		{#each shapes.shines as d}
			<path {d} fill="none" stroke="#FFF6DC" stroke-width="1.2" stroke-linecap="round" opacity="0.55" />
		{/each}
		{#key shimmer}
			{#if shimmer > 0}
				<g clip-path="url(#{uid}-clip)">
					<rect class="glint" x={HAIR_BOX.x - HAIR_BOX.w} y="0" width={HAIR_BOX.w} height={HAIR_BOX.h} fill="url(#{uid}-glint)" />
				</g>
			{/if}
		{/key}
	</svg>
{/if}

<style>
	.headwear {
		position: absolute;
		display: block;
		overflow: visible;
		pointer-events: none;
		z-index: 3;
	}
	/* The crest pivots on its holder at the crown. */
	.crest {
		transform-box: view-box;
		transform-origin: 46px 16px;
	}
	.crest.sway {
		animation: sway 2.4s ease-in-out infinite;
	}
	@keyframes sway {
		0%,
		100% {
			transform: rotate(0deg);
		}
		30% {
			transform: rotate(-2.5deg);
		}
		70% {
			transform: rotate(2deg);
		}
	}
	/* One pass of the glint, starting off the left and leaving off the right. */
	.glint {
		animation: glint 1.1s ease-out 1 both;
	}
	@keyframes glint {
		from {
			transform: translateX(0);
		}
		to {
			transform: translateX(232px);
		}
	}
</style>
