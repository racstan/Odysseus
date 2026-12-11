<script lang="ts">
	// The pill, and the bar it stretches into. The eyes never move: the bar grows from the pill
	// toward the middle of the screen. Click the eyes to open or close, drag them to move Odysseus,
	// right-click for the menu. Open: the message box, then the context meter and thinking level,
	// which float off the bar (App.svelte) once there is a message, so it has the whole bar.
	//
	// The eyes are pinned to the anchored corner and the body is laid out at the full bar width the
	// whole time, so opening and closing only move the clip edge: nothing inside reflows or slides.
	// A long message makes the bar taller, away from the eyes' row, up to INPUT_LINES; then the
	// message box scrolls.
	import { untrack } from "svelte";
	import { cubicOut } from "svelte/easing";
	import { fade } from "svelte/transition";
	import { ms } from "../lib/motion.ts";
	import Eyes from "../lib/eyes/Eyes.svelte";
	import Dots from "../lib/eyes/Dots.svelte";
	import Skin from "../lib/eyes/Skin.svelte";
	import HumanHead from "../lib/eyes/HumanHead.svelte";
	import FullBody from "../lib/eyes/FullBody.svelte";
	import { type Figure, poseFor } from "../lib/eyes/bodyArt.ts";
	import { faceState } from "../lib/appearance.svelte.ts";
	import { lookFor } from "../lib/eyes/look.ts";
	import { GAZE_REST_MS, gazeToward, TickleDetector } from "../lib/eyes/gaze.ts";
	import Meta from "./Meta.svelte";
	import { shell } from "../lib/shell.ts";
	import { INPUT_LINES } from "./stage.ts";
	import { browseDistance, browseKey, scrollTranscript } from "./browse.ts";
	import type { MainState } from "./state.svelte.ts";

	/** `open`: the bar is showing. `height`: the bar's height, taller than the pill for a long message.
	 * `width`: the open bar's width, wider while scrolled back through the conversation.
	 * `regrow`: snap to `width` with no transition (the bar flipping sides, App.svelte). */
	let {
		app,
		open,
		height,
		width,
		regrow = false,
		figure = null,
		finished = 0,
	}: {
		app: MainState;
		open: boolean;
		height: number;
		width: number;
		regrow?: boolean;
		/** The figure over the pill's corner (Avatar style: Head, Eyes only or Full body), or
		 * `null` for the classic pill's eyes. */
		figure?: Figure | null;
		/** Counts up when a task finishes well: the headwear glints. */
		finished?: number;
	} = $props();
	const geo = $derived(figure);

	// The full body waves hello when Odysseus appears and each time he is summoned.
	const GREET_MS = 1800;
	let greeting = $state(true);
	let wasOpen = untrack(() => open);
	$effect(() => {
		const t = setTimeout(() => (greeting = false), GREET_MS);
		return () => clearTimeout(t);
	});
	$effect(() => {
		const now = open;
		const opened = now && !wasOpen;
		wasOpen = now;
		if (!opened) return;
		greeting = true;
		const t = setTimeout(() => (greeting = false), GREET_MS);
		return () => {
			clearTimeout(t);
			greeting = false;
		};
	});
	const pose = $derived(poseFor(app.eyes.state, greeting && app.eyes.animate));

	let eyes: Eyes | undefined = $state();
	let dots: Dots | undefined = $state();
	let input: HTMLTextAreaElement | undefined = $state();
	let meta: HTMLElement | undefined = $state();

	$effect(() => app.eyes.attach(eyes));

	// The open bar does not fold while there is a draft.
	$effect(() => app.setDraft(app.draftText.trim().length > 0));

	$effect(() => {
		void app.focusTick;
		input?.focus({ preventScroll: true });
	});

	$effect(() => {
		const pos = app.pendingCursor;
		if (pos === null || !input) return;
		untrack(() => {
			app.pendingCursor = null;
			input?.setSelectionRange(pos, pos);
			input?.focus({ preventScroll: true });
		});
	});

	const d = $derived(app.dims);
	const shown = $derived(app.draftText);
	const activeSlashId = $derived(
		app.slashMenuOpen ? app.slashTrigger?.candidates[app.activeSlashIndex]?.id : undefined,
	);
	// Travelling to the pointer, the eyes lean the way they are going.
	const lean = $derived.by(() => {
		const t = app.travelling;
		const far = t ? Math.hypot(t.dx, t.dy) : 0;
		if (!t || far === 0) return { x: 0, y: 0 };
		const reach = d.eye * 0.2;
		return { x: (t.dx / far) * reach, y: (t.dy / far) * reach * 0.6 };
	});
	const LINE = 1.45;
	const maxInput = $derived(Math.ceil(app.dims.font * LINE * INPUT_LINES));

	let start: { x: number; y: number } | null = null;

	// Dropped files' paths join the message, after anything already typed.
	$effect(() => {
		const add = app.insert;
		if (add === null) return;
		untrack(() => {
			const before = app.draftText.trimEnd();
			const next = before ? `${before} ${add} ` : `${add} `;
			app.insert = null;
			app.setDraftInput(next, next.length);
			app.pendingCursor = next.length;
		});
	});

	// The eyes follow the pointer across the screen while they are awake and at rest, and feel it
	// being shaken for Confusion (SPEC §4). The shell reports the pointer only while asked to.
	let eyesButton: HTMLButtonElement | undefined = $state();
	$effect(() => {
		const on = app.eyes.wantsPointer;
		void shell.gazeFollow(on).catch(() => {});
		if (!on) app.pointer = null;
	});
	// A pointer that stays still a while is let go of: the eyes drift back to the middle.
	$effect(() => {
		if (!app.pointer) return;
		const rest = setTimeout(() => (app.pointer = null), GAZE_REST_MS);
		return () => clearTimeout(rest);
	});
	const follow = $derived.by((): [number, number] => {
		const at = app.pointer;
		if (!at || !eyesButton || !app.eyes.follows) return [0, 0];
		const r = eyesButton.getBoundingClientRect();
		return gazeToward(at.x - (r.left + r.width / 2), at.y - (r.top + r.height / 2), d.eye);
	});

	// A quick rub back and forth over the eyes, with no button down, tickles them.
	const tickle = $derived(new TickleDetector(d.eye));

	// A press doesn't focus the eyes (onmousedown): focus stays in the message box while the bar is
	// dragged, and the next key press doesn't ring the eyes. Tab still reaches them.
	function onpointerdown(event: PointerEvent) {
		if (event.button !== 0) return;
		start = { x: event.screenX, y: event.screenY };
	}

	// The pointer on the eyes keeps them awake, and wakes them too (SPEC §4).
	// touch() restarts the sleep timer, so it is rationed while the pointer moves.
	let lastTouch = 0;
	function wakeEyes() {
		const now = performance.now();
		if (app.eyes.sleeping ? !app.eyes.lively : now - lastTouch < 2000) return;
		lastTouch = now;
		app.eyes.touch();
	}

	function onpointermove(event: PointerEvent) {
		if (event.buttons === 0 && event.pointerType === "mouse" && tickle.move(event.timeStamp, event.clientX, event.clientY)) app.eyes.tickled();
		wakeEyes();
		if (!start) return;
		if (Math.hypot(event.screenX - start.x, event.screenY - start.y) > 3) {
			start = null;
			app.eyes.hoverLeave();
			void shell.startDrag(event.pointerType);
		}
	}

	function onpointerup() {
		if (start) void (open ? app.hide() : app.summon());
		start = null;
	}

	function oncontextmenu(event: MouseEvent) {
		event.preventDefault();
		void shell.contextMenu();
	}

	function autosize() {
		if (!input) return;
		input.style.height = "auto";
		const full = input.scrollHeight;
		input.style.height = `${Math.min(full, maxInput)}px`;
		input.classList.toggle("scrolls", full > maxInput);
	}

	$effect(() => {
		void shown;
		void maxInput;
		// The meter leaving the bar widens the box: fewer lines.
		void app.crowded;
		autosize();
	});

	// The meter and thinking level stay in the bar until the message reaches them, then float off
	// it (App.svelte) to give the message the whole bar. They come back once it is short again,
	// well clear of where they would sit, so they don't hop in and out at one width.
	let metaW = 0;
	let measurer: CanvasRenderingContext2D | null = null;
	$effect(() => {
		const value = shown;
		void width;
		void maxInput;
		untrack(() => {
			if (!input) return;
			if (!value.trim()) return void (app.crowded = false);
			if (value.includes("\n")) return void (app.crowded = true);
			if (meta) metaW = meta.offsetWidth;
			const room = input.clientWidth - (meta ? 0 : metaW);
			measurer ??= document.createElement("canvas").getContext("2d");
			if (!measurer) return;
			measurer.font = getComputedStyle(input).font;
			const used = measurer.measureText(value).width;
			if (!app.crowded && used > room - 16) app.crowded = true;
			else if (app.crowded && used < room - 56) app.crowded = false;
		});
	});

	// A new thinking level: the eyes perk up and the new colour sweeps along the face, more for
	// higher levels; back to the bottom, both settle. Not for the level Hermes starts with.
	let lastLevel: { level: string; known: boolean } | null = null;
	$effect(() => {
		const level = app.thinking;
		const known = app.thinkingLevel !== null;
		const from = lastLevel;
		lastLevel = { level, known };
		if (!from?.known || from.level === level) return;
		untrack(() => {
			const levels: string[] = app.thinkingLevels;
			const at = Math.max(0, levels.indexOf(level));
			const strength = levels.length > 1 ? at / (levels.length - 1) : 1;
			const calm = at < levels.indexOf(from.level);
			app.eyes.touch();
			eyes?.perk(strength, calm);
			dots?.burst(calm ? "calm" : "level", { tone: app.tint, strength });
		});
	});

	// Auto-collapse: as the bar eases shut on its own, the eyes settle with a slow half blink and a dip.
	$effect(() => {
		if (app.folding) untrack(() => eyes?.perk(0, true));
	});

	function syncDraft(el: HTMLTextAreaElement) {
		app.setDraftInput(el.value, el.selectionStart ?? el.value.length);
	}

	function onkeydown(event: KeyboardEvent) {
		if (app.slashMenuOpen && !event.isComposing && !event.ctrlKey && !event.altKey && !event.metaKey) {
			if (event.key === "ArrowDown") {
				event.preventDefault();
				app.moveSlashSelection(1, true);
				return;
			}
			if (event.key === "ArrowUp") {
				event.preventDefault();
				app.moveSlashSelection(-1, true);
				return;
			}
			if (event.key === "PageDown") {
				event.preventDefault();
				app.moveSlashSelection(6, false);
				return;
			}
			if (event.key === "PageUp") {
				event.preventDefault();
				app.moveSlashSelection(-6, false);
				return;
			}
			if (event.key === "Tab" && !event.shiftKey) {
				event.preventDefault();
				app.pickSlashCandidate(undefined, "complete");
				return;
			}
			if (event.key === "Escape") {
				event.preventDefault();
				event.stopPropagation();
				app.dismissSlash();
				return;
			}
			if (event.key === "Enter" && !event.shiftKey) {
				event.preventDefault();
				app.pickSlashCandidate(undefined, "enter");
				return;
			}
		}
		const press = { key: event.key, ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey, meta: event.metaKey };
		const step = event.isComposing ? null : browseKey(press, (event.currentTarget as HTMLTextAreaElement).value);
		if (step) {
			const browse = app.browse(step.dir);
			if (browse) event.preventDefault();
			if (browse === "scroll" && scrollTranscript((h) => browseDistance(step, h), false) === "end") void app.toggleTranscript();
			return;
		}
		if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
			event.preventDefault();
			if (app.needsHermes) {
				// Nothing can be sent yet: take the user to the Hermes card instead of doing nothing.
				document.querySelector<HTMLElement>(".status button")?.focus();
				return;
			}
			void app.submit(app.draftText);
		}
	}

	/** The wheel over the open bar reads back through the thread (browse.ts), unless it scrolls the message box. */
	function onwheel(event: WheelEvent) {
		if (!open || event.deltaY === 0) return;
		const box = (event.target as HTMLElement).closest("textarea");
		if (box && box.scrollHeight > box.clientHeight) return;
		if (app.browse(event.deltaY < 0 ? -1 : 1) === "scroll" && scrollTranscript(event.deltaY, true) === "end") void app.toggleTranscript();
	}

	function onkeyup(event: KeyboardEvent) {
		if (event.key === "ArrowLeft" || event.key === "ArrowRight" || event.key === "Home" || event.key === "End") {
			syncDraft(event.currentTarget as HTMLTextAreaElement);
		}
	}
</script>

<div
	class="head"
	class:open
	class:regrow
	class:right={app.layout.alignRight}
	class:above={app.layout.above}
	class:tall={height > d.pillH}
	class:travelling={app.travelling !== null}
	class:arrived={app.arrived}
	class:dragging={app.eyes.dragging}
	class:folding={app.folding && !open}
	class:human={geo !== null}
	style:--lean-x="{lean.x}px"
	style:--lean-y="{lean.y}px"
	style:width="{open ? width : d.pillW}px"
	style:height="{height}px"
	style:--font="{d.font}px"
	style:--pill-w="{d.pillW}px"
	style:--pill-h="{d.pillH}px"
	style:--radius="{d.pillH / 2}px"
	style:--body-w="{width - d.pillW}px"
	style:--eye="{d.eye}px"
	style:--drop-tint={app.tint}
	{onwheel}
>
	<!-- The face (skin or the default dark face) under the dot field, so the dots show on it. -->
	{#if !geo}
		<div class="face-slot" aria-hidden="true">
			<Skin tone={faceState.skin} eyeSize={d.eye} width={d.pillW} height={d.pillH} />
		</div>
	{/if}
	{#if !geo || open}
	<Dots
		bind:this={dots}
		width={open ? width : d.pillW}
		{height}
		pillW={d.pillW}
		pillH={d.pillH}
		alignRight={app.layout.alignRight}
		above={app.layout.above}
		expression={app.eyes.state}
		colour={lookFor(app.eyes.state, app.tint).colour}
		animate={app.eyes.animate}
		reduceMotion={app.eyes.reduceMotion}
		still={app.eyes.hoverStill}
		hoverStrength={app.eyes.motion.hover.intensity}
		pressure={app.eyes.pressure}
	/>
	{/if}
	{#if !geo}
	<button
		bind:this={eyesButton}
		class="eyes"
		type="button"
		aria-label={open ? "Close Odysseus" : "Open Odysseus"}
		{onpointerdown}
		onmousedown={(event) => event.preventDefault()}
		onpointerenter={() => {
			wakeEyes();
			app.eyes.hoverEnter();
		}}
		{onpointermove}
		onpointerleave={() => {
			tickle.reset();
			app.eyes.hoverLeave();
		}}
		{onpointerup}
		{oncontextmenu}
		onclick={(event) => {
			if (event.detail === 0) void (open ? app.hide() : app.summon());
		}}
	>
		<Eyes
			bind:this={eyes}
			expression={app.eyes.state}
			tint={app.tint}
			lid={app.lid}
			eyeSize={d.eye}
			spacing={d.spacing}
			animate={app.eyes.animate}
			working={app.eyes.working}
			reduceMotion={app.eyes.reduceMotion}
			{follow}
			gaze={app.eyes.gaze}
			motion={app.eyes.motion}
			microScale={app.eyes.microScale}
			hoverStill={app.eyes.hoverStill}
			onsaccade={(from, to) => app.eyes.saccaded(from, to)}
			pressure={app.eyes.pressure}
			face={false}
		/>
		{#if app.updateReady && !open}
			<span class="badges">
				<span class="dot update" title="Odysseus {app.updateReady} installs when you quit or restart"></span>
			</span>
		{/if}
	</button>
	{/if}

	{#if open}
		<div class="body" in:fade={{ duration: ms(180), delay: ms(60), easing: cubicOut }} out:fade={{ duration: ms(app.folding ? 240 : 110) }}>
			<div class="field" bind:clientHeight={app.inputH}>
				<textarea
					bind:this={input}
					value={shown}
					rows="1"
					placeholder={app.needsHermes ? "Hermes is not ready" : app.busy ? "Steer the reply" : "Ask anything"}
					disabled={app.needsHermes}
					aria-label="Message"
					aria-autocomplete="list"
					aria-controls={app.slashMenuOpen ? "slash-menu" : undefined}
					aria-activedescendant={activeSlashId}
					{onkeydown}
					{onkeyup}
					onclick={(event) => syncDraft(event.currentTarget)}
					oninput={(event) => syncDraft(event.currentTarget)}
				></textarea>
			</div>

			{#if !app.showsStatus && !app.crowded}
				<div class="meta" bind:this={meta} in:fade={{ duration: ms(160), easing: cubicOut }}><Meta {app} /></div>
			{/if}
		</div>
	{/if}
</div>

<!-- The human eyes and brows, for the head, the full body's head, or on their own. -->
{#snippet humanEyes()}
	<Eyes
		bind:this={eyes}
		human
		expression={app.eyes.state}
		tint={app.tint}
		lid={app.lid}
		eyeSize={geo?.eyeSize ?? 0}
		spacing={geo?.spacing ?? 0}
		animate={app.eyes.animate}
		working={app.eyes.working}
		reduceMotion={app.eyes.reduceMotion}
		{follow}
		gaze={app.eyes.gaze}
		motion={app.eyes.motion}
		microScale={app.eyes.microScale}
		hoverStill={app.eyes.hoverStill}
		onsaccade={(from, to) => app.eyes.saccaded(from, to)}
		pressure={app.eyes.pressure}
		face={false}
		lashes="none"
		brows={faceState.headBrows ? "thick" : "none"}
		browColour="#3A2618"
		mouth="none"
		nose="none"
		mustache="none"
		skin={null}
	/>
{/snippet}

<!-- The figure (the human head, the eyes alone, or the full body) sits over the pill's corner,
     outside the bar's clip, as big as it needs. -->
{#if geo}
	<div
		class="human-anchor"
		class:right={app.layout.alignRight}
		class:above={app.layout.above}
		style:width="{d.pillW}px"
		style:height="{d.pillH}px"
	>
		<button
			bind:this={eyesButton}
			class="human-head"
			class:travelling={app.travelling !== null}
			type="button"
			aria-label={open ? "Close Odysseus" : "Open Odysseus"}
			style:width="{geo.width}px"
			style:height="{geo.height}px"
			style:left="{(d.pillW - geo.width) / 2}px"
			style:top="{app.layout.above ? 0 : d.pillH - geo.height}px"
			{onpointerdown}
			onmousedown={(event) => event.preventDefault()}
			onpointerenter={() => {
				wakeEyes();
				app.eyes.hoverEnter();
			}}
			{onpointermove}
			onpointerleave={() => {
				tickle.reset();
				app.eyes.hoverLeave();
			}}
			{onpointerup}
			{oncontextmenu}
			onclick={(event) => {
				if (event.detail === 0) void (open ? app.hide() : app.summon());
			}}
		>
			{#if geo.kind === "body" && geo.body}
				<FullBody
					geo={geo.body}
					build={faceState.bodyBuild}
					outfit={faceState.bodyOutfit}
					{pose}
					headwear={faceState.headwear}
					hair={faceState.headHair}
					beard={faceState.headBeard}
					mustache={faceState.headMustache}
					blush={faceState.headBlush}
					skin={faceState.skin}
					mouth={faceState.mouth}
					expression={app.eyes.state}
					animate={app.eyes.animate}
					reduceMotion={app.eyes.reduceMotion}
					working={app.busy && faceState.crestSway}
					shimmer={faceState.finishGlint ? finished : 0}
					eyeLayer={humanEyes}
				/>
			{:else if geo.kind === "head" && geo.head}
				<HumanHead
					geo={geo.head}
					headwear={faceState.headwear}
					hair={faceState.headHair}
					beard={faceState.headBeard}
					mustache={faceState.headMustache}
					blush={faceState.headBlush}
					skin={faceState.skin}
					mouth={faceState.mouth}
					expression={app.eyes.state}
					animate={app.eyes.animate}
					reduceMotion={app.eyes.reduceMotion}
					working={app.busy && faceState.crestSway}
					shimmer={faceState.finishGlint ? finished : 0}
					eyeLayer={humanEyes}
				/>
			{:else}
				<div class="eyes-only" style:left="{geo.eyes.x}px" style:top="{geo.eyes.y}px">{@render humanEyes()}</div>
			{/if}
			{#if app.updateReady && !open}
				<span class="badges">
					<span class="dot update" title="Odysseus {app.updateReady} installs when you quit or restart"></span>
				</span>
			{/if}
		</button>
	</div>
{/if}

<style>
	.head {
		position: absolute;
		/* clip, not hidden: a hidden box can be scrolled, and focusing the message box while the
		   bar is still narrow would scroll it into view, sliding the eyes. */
		overflow: clip;
		/* No outline: the dark face and the eyes are the edge. */
		/* Half the pill's height, in px: a bar that grows taller keeps the same corners. */
		border-radius: var(--radius);
		background: radial-gradient(ellipse 72% 72% at 50% 28%, var(--face-hi), var(--face-lo));
		/* A theme's rim and inner glow; Midnight has none. */
		box-shadow:
			inset 0 0 0 1px var(--rim);
		/* Closing eases in and finishes before the shell trims the window (App.svelte, 240 ms). */
		transition:
			width 190ms cubic-bezier(0.4, 0, 0.6, 1),
			height 120ms cubic-bezier(0.22, 1, 0.36, 1);
		contain: layout paint;
	}
	/* Auto-collapse folds slower and eases both ways (AUTO_FOLD_MS in stage.ts; App.svelte waits for it). */
	.head.folding {
		transition:
			width 520ms cubic-bezier(0.65, 0, 0.35, 1),
			height 300ms cubic-bezier(0.65, 0, 0.35, 1);
	}
	.head.open {
		transition:
			width 260ms cubic-bezier(0.22, 1, 0.36, 1),
			height 120ms cubic-bezier(0.22, 1, 0.36, 1);
	}
	/* After .open, which would otherwise win: the bar flipping sides snaps to the pill's width. */
	.head.regrow,
	.head.regrow .body {
		transition: none;
	}
	/* The eyes sit in the anchored corner, in a box the size of the pill: left on the left half of
	   the screen, right on the right half, and at the bottom when the bar grows upward. */
	.eyes {
		position: absolute;
		top: 0;
		left: 0;
		z-index: 1;
		display: grid;
		place-items: center;
		width: var(--pill-w);
		height: var(--pill-h);
		padding: 0;
		border: 0;
		border-radius: 999px;
		background: none;
		cursor: pointer;
		user-select: none;
		touch-action: none;
	}
	.right .eyes,
	.right .face-slot {
		left: auto;
		right: 0;
	}
	.above .eyes,
	.above .face-slot {
		top: auto;
		bottom: 0;
	}
	.face-slot {
		position: absolute;
		top: 0;
		left: 0;
		width: var(--pill-w);
		height: var(--pill-h);
		pointer-events: none;
	}
	/* The head draws its own face: the pill behind it is see-through until the bar opens. */
	.head.human:not(.open) {
		background: none;
		box-shadow: none;
	}
	.human-anchor {
		position: absolute;
		top: var(--strip, 0);
		left: 0;
		z-index: 2;
		pointer-events: none;
	}
	.human-anchor.right {
		left: auto;
		right: 0;
	}
	.human-anchor.above {
		top: auto;
		bottom: var(--strip, 0);
	}
	.human-head {
		position: absolute;
		padding: 0;
		border: 0;
		border-radius: 40%;
		background: none;
		cursor: pointer;
		user-select: none;
		touch-action: none;
		pointer-events: auto;
		transition: scale 260ms cubic-bezier(0.3, 1.6, 0.5, 1);
	}
	.human-head:active {
		scale: 0.95;
		transition-duration: 80ms;
	}
	.human-head.travelling {
		scale: 1.06 0.95;
		transition-duration: 160ms;
	}
	/* On their own, over any desktop: a soft light halo keeps the dark brows and outline readable. */
	.eyes-only {
		position: absolute;
		filter: drop-shadow(0 0 1.5px rgb(255 255 255 / 0.6)) drop-shadow(0 1px 2px rgb(0 0 0 / 0.25));
	}
	.human-head .badges {
		top: 8%;
		right: 12%;
	}
	.eyes:focus-visible {
		outline-offset: -3px;
	}
	/* A press squeezes the eyes a little; letting go springs back. */
	.eyes :global(.glancer) {
		transition:
			scale 260ms cubic-bezier(0.3, 1.6, 0.5, 1),
			translate 260ms cubic-bezier(0.3, 1.6, 0.5, 1);
	}
	.eyes:active :global(.glancer) {
		scale: 0.9;
		transition-duration: 80ms;
	}
	/* On the way to the pointer the eyes lean into the trip and stretch a touch; arriving, they
	   settle with a wobble. All inside the pill, so the window's outline never clips it. */
	.travelling .eyes :global(.glancer) {
		scale: 1.08 0.92;
		translate: var(--lean-x, 0) var(--lean-y, 0);
		transition:
			scale 160ms ease-out,
			translate 160ms ease-out;
	}
	/* Opening: a small crouch (anticipation) then a stretch and settle as the bar grows; closing,
	   the eyes squeeze in and spring back. Compositor-only (scale), and none under reduced motion
	   (theme.css). */
	.open .eyes :global(.glancer) {
		animation: bar-open 480ms cubic-bezier(0.3, 0.7, 0.4, 1);
	}
	.head:not(.open) .eyes :global(.glancer) {
		animation: bar-close 380ms cubic-bezier(0.3, 0.7, 0.4, 1);
	}
	@keyframes bar-open {
		0% {
			scale: 1 1;
		}
		22% {
			scale: 1.07 0.88;
		}
		55% {
			scale: 0.97 1.08;
		}
		100% {
			scale: 1 1;
		}
	}
	@keyframes bar-close {
		0% {
			scale: 1 1;
		}
		30% {
			scale: 0.94 1.06;
		}
		65% {
			scale: 1.03 0.96;
		}
		100% {
			scale: 1 1;
		}
	}
	.arrived .eyes :global(.glancer) {
		animation: settle 620ms cubic-bezier(0.3, 0.6, 0.4, 1);
	}
	@keyframes settle {
		0% {
			scale: 1.14 0.84;
		}
		35% {
			scale: 0.93 1.1;
		}
		65% {
			scale: 1.04 0.97;
		}
		100% {
			scale: 1;
		}
	}
	/* Files held over Odysseus: the edge lights up in the eyes' colour, and the eyes lean in. */
	.head::after {
		content: "";
		position: absolute;
		inset: 0;
		border-radius: inherit;
		box-shadow: inset 0 0 0 2px var(--drop-tint, #5ef6f0);
		opacity: 0;
		transition: opacity 160ms ease;
		pointer-events: none;
	}
	.dragging::after {
		opacity: 0.75;
	}
	.dragging .eyes :global(.glancer) {
		scale: 1.08;
		transition: scale 180ms cubic-bezier(0.3, 1.6, 0.5, 1);
	}
	/* Status under the eyes, centred between them and the pill's lower edge: a dot in the accent
	   when an update is waiting (SPEC §1). Static: no pulse. */
	.badges {
		position: absolute;
		left: 0;
		right: 0;
		top: calc((var(--pill-h) + var(--eye)) / 2 + (var(--pill-h) - var(--eye)) / 4);
		translate: 0 -50%;
		display: flex;
		justify-content: center;
		gap: 4px;
		pointer-events: none;
	}
	.dot {
		width: 5px;
		height: 5px;
		border-radius: 50%;
	}
	.dot.update {
		background: var(--accent);
	}
	/* Fixed at the open width, beside the eyes, so it is uncovered rather than squeezed. */
	.body {
		position: absolute;
		top: 0;
		bottom: 0;
		left: var(--pill-w);
		width: var(--body-w);
		display: flex;
		align-items: center;
		transition: width 260ms cubic-bezier(0.22, 1, 0.36, 1);
	}
	.right .body {
		left: auto;
		right: var(--pill-w);
	}
	/* On the eyes' side the message box and meter keep clear of any lock of hair falling over the
	   bar (App.svelte). */
	.head:not(.right) .body {
		padding-left: var(--hair-in, 0px);
	}
	.head.right .body {
		padding-right: var(--hair-in, 0px);
	}
	.field {
		flex: 1;
		/* Room for "Ask anything": the meta's model chip gives way first. */
		min-width: 8em;
		display: grid;
		gap: 7px;
	}
	.head:not(.right) .field {
		padding-right: 12px;
	}
	.head.right .field {
		padding-left: 20px;
		padding-right: 12px;
	}
	textarea {
		display: block;
		width: 100%;
		resize: none;
		border: 0;
		outline: none;
		background: none;
		font-size: var(--font);
		line-height: 1.45;
		padding: 0;
		overflow-y: hidden;
		transition: color 160ms;
	}
	/* Past INPUT_LINES the box scrolls, with the bar's thin thumb. */
	textarea:global(.scrolls) {
		overflow-y: auto;
		padding-right: 6px;
	}
	textarea::-webkit-scrollbar {
		width: 4px;
	}
	textarea::-webkit-scrollbar-thumb {
		border: 0;
		background: rgb(var(--ink) / 0.2);
	}
	textarea::placeholder {
		color: var(--muted);
		/* One line, cut short: the meta row can leave the box narrow (update). */
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	/* The bar is the input: the caret shows focus, a ring around the text would box it in. */
	textarea:focus-visible {
		outline: none;
	}
	.meta {
		flex: 0 1 auto;
		min-width: 0;
		align-self: flex-start;
		height: var(--pill-h);
		display: flex;
		align-items: center;
	}
	.above .meta {
		align-self: flex-end;
	}
	.head:not(.right) .meta {
		padding-right: 14px;
	}
	.head.right .meta {
		padding-right: 2px;
	}
</style>
