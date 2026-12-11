<script lang="ts">
	// The main window: a fixed stage with the pill in one corner (see stage.ts). The pill opens
	// into the bar in place, and replies show in a bubble under it, or over it low on the screen.
	import { untrack } from "svelte";
	import { cubicIn } from "svelte/easing";
	import { fly } from "svelte/transition";
	import { ms, pop } from "../lib/motion.ts";
	import { shell } from "../lib/shell.ts";
	import "../lib/theme.css";
	import Attachments from "./Attachments.svelte";
	import Status from "./Status.svelte";
	import Head from "./Head.svelte";
	import FaceParts from "../lib/eyes/FaceParts.svelte";
	import Hair from "../lib/eyes/Hair.svelte";
	import Headwear from "../lib/eyes/Headwear.svelte";
	import { beardBelow, lookReach } from "../lib/eyes/addons.ts";
	import { headHeightFor } from "../lib/eyes/headArt.ts";
	import { figureFor, figureRoom } from "../lib/eyes/bodyArt.ts";
	import { HEAD_SIZE_AUTO, partColours } from "../lib/appearance.ts";
	import { faceState } from "../lib/appearance.svelte.ts";
	import Meta from "./Meta.svelte";
	import HotkeyHints from "./HotkeyHints.svelte";
	import ReplyBubble from "./ReplyBubble.svelte";
	import SlashMenu from "./SlashMenu.svelte";
	import { AUTO_FOLD_MS, barWidth, GAP, headHeight, type HairRoom, NO_HAIR, sideFor, STRIP, stageSize, stripFor, wideReasons } from "./stage.ts";
	import { MainState } from "./state.svelte.ts";
	import TranscriptList from "./TranscriptList.svelte";
	import { atEnd, endGuard } from "./browse.ts";

	const app = new MainState();
	void app.init();

	// Outside Tauri the page shows the stage on a stand-in desktop.
	const framed = !("__TAURI_INTERNALS__" in window);

	const d = $derived(app.dims);
	// Hair (Settings > Appearance) may rise well above the pill, and long hair falls past its
	// sides and bottom: while it is on, the window keeps room for it, drawn or not, so showing
	// and hiding it never moves the window.
	// Headwear (a helmet or laurel) sits over the hair and needs the same kind of room.
	// The human head (Avatar: Head) has the same kind of room: the whole head, hair, beard and
	// headwear, rising away from the bubble. The pill's own hair and beard are not drawn then.
	// The other figures (Avatar style: Eyes only, Full body) stand there the same way, the full
	// body's feet on the pill's bottom: the window keeps room for all of it at any size.
	const figure = $derived(faceState.avatar === "pill" ? null : figureFor(faceState.avatar, headHeightFor(faceState.headSize, app.settings?.eyes.size, HEAD_SIZE_AUTO)));
	const wearsHair = $derived(figure === null && (faceState.hair !== "none" || faceState.headwear !== "none"));
	const hairRoom: HairRoom = $derived(
		figure !== null ? figureRoom(figure.width, figure.height, d.pillW, d.pillH, app.layout.above) : wearsHair ? lookReach(faceState.hair, faceState.headwear, d.pillW) : NO_HAIR,
	);
	const strip = $derived(stripFor(app.layout, hairRoom, d.pillH));
	const side = $derived(sideFor(hairRoom));
	const stage = $derived(stageSize(d, strip, side));
	const open = $derived(app.mode !== "pill");
	const transcript = $derived(app.mode === "transcript");
	const barOpen = $derived(open);
	// A long message makes the bar taller; the bubble gives up that much room.
	const headH = $derived(barOpen ? Math.min(headHeight(d, app.inputH), stage.h - strip - GAP - 120) : d.pillH);
	const bubbleMax = $derived(d.bubbleMax - (headH - d.pillH));
	const showReply = $derived(app.reply !== null && (open || app.bubbleOpen));
	const showHints = $derived(app.hotkeyHints && app.settings !== null);
	const showSlash = $derived(barOpen && app.slashMenuOpen);
	// Attachments float as pills of their own on the bubble's side of the bar. Once the message
	// reaches them the meter and thinking level float off the bar too, to give it the whole bar: into
	// the strip on the pill's far side, or, with the pill against that screen edge, as one pill
	// beside the attachments.
	const attached = $derived(app.selectionChip !== null || app.imageChip !== null);
	const floatMeta = $derived(barOpen && !app.showsStatus && app.crowded);
	// The head stands in the strip, so the meter floats beside the attachments instead.
	const inStrip = $derived(floatMeta && (app.layout.room ?? true) && figure === null);
	const metaInRow = $derived(floatMeta && !inStrip);
	const showChips = $derived(barOpen && !app.showsStatus && (attached || metaInRow));
	let stripW = $state(0);
	/** The chips' rows (they wrap when crowded). */
	let chipsH = $state(0);
	const chipsOffset = $derived(showChips ? chipsH + 6 : 0);
	const showBubble = $derived((open && (app.showsStatus || transcript)) || showReply || app.toast !== null || showChips);
	const above = $derived(app.layout.above);
	// Hair (an add-on) sits round the eyes, closed or open, and over the open bar where a lock
	// falls onto it; not where the strip's pills or a bubble above the pill would be.
	const showHair = $derived(wearsHair && !inStrip && !(above && showBubble));
	// How far the hair falls over the open bar past the eyes' box: the message box keeps clear of it.
	const hairIn = $derived((showHair || figure !== null) && barOpen ? (app.layout.alignRight ? hairRoom.left : hairRoom.right) : 0);
	// The mustache and beard sit on the pill's end while the head is pill-high.
	const showFace = $derived(figure === null && (faceState.mustache !== "none" || faceState.beard !== "none") && headH <= d.pillH);
	const colours = $derived(partColours(faceState));
	// Scrolled back through the conversation over the reply bubble: the bar and bubble widen to
	// read it, and narrow again back at the end.
	let browsing = $state(false);
	$effect(() => {
		if (!showReply || transcript) browsing = false;
	});
	const barW = $derived(barWidth(d, wideReasons({ browsing: browsing && showReply && !transcript })));

	// Near a screen edge the open bar can flip to the pill's other side (a new corner of the
	// stage). Instead of jumping there, it grows out of the pill again on the new side, as when it
	// opens, and the bubble pops in again. Reduced motion skips both (no transitions).
	const corner = $derived(`${app.layout.alignRight}:${app.layout.above}`);
	let regrow = $state(false);
	let lastCorner = "";
	$effect(() => {
		const now = corner;
		if (lastCorner && now !== lastCorner && ms(1) && untrack(() => barOpen)) {
			regrow = true;
			// Two frames: one drawn at the pill's width with transitions off (Head), then the open
			// transition grows it.
			requestAnimationFrame(() => requestAnimationFrame(() => (regrow = false)));
		}
		lastCorner = now;
	});

	// A task that finished well (a reply or action ended, not stopped or failed): the headwear
	// glints once. Counted up so each finish plays it again.
	let finished = $state(0);
	let wasBusy = false;
	$effect(() => {
		const busy = app.busy;
		if (wasBusy && !busy && app.reply && !app.reply.aborted && !app.reply.error) finished = untrack(() => finished) + 1;
		wasBusy = busy;
	});

	// Loops (pulse, bounce) run while anything is showing or happening, not on the idle pill.
	$effect(() => {
		app.eyes.setBarVisible(barOpen || app.bubbleOpen || app.busy);
	});

	// The shell reads the caret only while the eyes are awake.
	$effect(() => {
		void shell.eyesAwake(app.eyes.awake).catch(() => {});
	});

	// Tell the shell what is drawn. Growth is reported at once so nothing is clipped; shrinking
	// waits for the close animation so it isn't cut off. The shell trims the window a frame or two
	// after a report, so a growing bubble (a streamed reply adds a line at a time) is reported with
	// room to spare, in steps; otherwise each new line would show cut off for a frame.
	const STEP = 48;
	const roomy = (h: number) => Math.ceil((h + STEP / 2) / STEP) * STEP;
	let bubbleH = $state(0);
	// The hints draw over the bubble, so the window only has to be as tall as the taller of the two.
	let hintH = $state(0);
	let slashH = $state(0);
	// A hovered selection unrolls over the reply, and past it when the reply is short or gone.
	let peekH = $state(0);
	type Drawn = { headW: number; headH: number; bubbleH: number; bubbleW: number; stripW: number; hair: HairRoom; hairRoom: HairRoom; beardH: number; key: string };
	let sent: Drawn | null = null;
	let shrinkTimer: ReturnType<typeof setTimeout> | undefined;
	$effect(() => {
		const next: Drawn = {
			headW: barOpen ? barW : d.pillW,
			headH,
			bubbleH: Math.max(
				showBubble ? roomy(bubbleH) : 0,
				showHints ? Math.ceil(hintH) : 0,
				showSlash ? Math.ceil(slashH + chipsOffset) : 0,
				showBubble && peekH ? roomy(peekH) : 0,
			),
			// The hints are as wide as the bar at most.
			bubbleW: showBubble || showSlash ? barW : d.barW,
			stripW: inStrip ? Math.ceil(stripW) : 0,
			hair: showHair || figure !== null ? hairRoom : NO_HAIR,
			hairRoom,
			beardH: showFace && faceState.beard !== "none" ? beardBelow(d.pillW) : 0,
			key: `${app.settings?.eyes.size}:${app.layout.alignRight}:${app.layout.above}:${strip}:${side}`,
		};
		const dims = d;
		clearTimeout(shrinkTimer);
		const send = (drawn: Drawn, headRoom = drawn.headH) => {
			sent = { ...drawn, headH: headRoom };
			void app.reportShape(dims, { ...drawn, headRoom });
		};
		if (sent && sent.headW === next.headW && sent.headH === next.headH && sent.bubbleH === next.bubbleH && sent.bubbleW === next.bubbleW && sent.stripW === next.stripW && sent.hair.above === next.hair.above && sent.hair.down === next.hair.down && sent.beardH === next.beardH && sent.key === next.key) return;
		const same = sent !== null && sent.key === next.key;
		// The strip's pills leave at once, so there is nothing to wait for there.
		const shrinking = same && sent !== null && (next.headW < sent.headW || next.bubbleH < sent.bubbleH || next.bubbleW < sent.bubbleW);
		const shorter = same && sent !== null && next.headH < sent.headH;
		// Narrowing after scrolling back takes 260 ms; closing the bar, less; an auto-collapse, more.
		const wait = app.folding ? AUTO_FOLD_MS + 40 : next.bubbleW < (sent?.bubbleW ?? 0) || next.headW < (sent?.headW ?? 0) ? 280 : 240;
		if (shrinking) shrinkTimer = setTimeout(() => send(next), wait);
		else if (shorter && sent) {
			// The bar is getting shorter and the bubble moves up with it at once: give the bubble
			// its new place now, and keep the bar's old outline until it has finished shrinking.
			send(next, sent.headH);
			shrinkTimer = setTimeout(() => send(next), app.folding ? AUTO_FOLD_MS + 40 : 240);
		} else send(next);
	});

	function onkeydown(event: KeyboardEvent) {
		const press = { key: event.key, ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey, meta: event.metaKey };
		if (app.key(press)) event.preventDefault();
		else if (undoesToast(event)) {
			event.preventDefault();
			app.toast?.action?.run();
		}
	}

	/** Ctrl+Z while an Undo toast is up undoes it, unless it would undo typing in a field. */
	function undoesToast(event: KeyboardEvent): boolean {
		if (!app.toast?.action || event.key.toLowerCase() !== "z" || !event.ctrlKey || event.altKey || event.shiftKey) return false;
		const field = document.activeElement;
		const typing = (field instanceof HTMLTextAreaElement || field instanceof HTMLInputElement) && field.value !== "";
		return !typing;
	}

	// A click on the bubble under the resting pill opens the bar, unless it hit a control.
	function onBubbleClick(event: MouseEvent) {
		if (open) return;
		if ((event.target as HTMLElement).closest("button, a, summary, details, input, textarea, select")) return;
		void app.summon();
	}

	// Turning the wheel down past the newest message closes the transcript (browse.ts EndGuard).
	function transcriptWheel(event: WheelEvent) {
		if (event.deltaY === 0) return;
		const list = (event.currentTarget as HTMLElement).querySelector<HTMLElement>(".list");
		if (list && endGuard.step(event.deltaY > 0, atEnd(list), performance.now(), true)) void app.toggleTranscript();
	}
</script>

<!-- Any of these over Odysseus keeps the open bar from folding away when idle. -->
<!-- Nothing in the bar is draggable: a press-and-drag on the message (selected text, a link in
     the reply) would lift a ghost copy of it off the bar. Files dropped in from outside still land. -->
<svelte:window
	{onkeydown}
	onpointermove={() => app.nudge()}
	onpointerdown={() => app.nudge()}
	onwheel={() => app.nudge()}
	oninput={() => app.nudge()}
	ondragstart={(event) => event.preventDefault()}
/>

<div class="root" class:framed>
	<div
		class="stage"
		class:right={app.layout.alignRight}
		class:above
		style:width="{stage.w - side}px"
		style:height="{stage.h}px"
		style:--strip="{strip}px"
		style:--side="{side}px"
		style:--chips="{strip - STRIP}px"
		style:--gap="{strip + headH + GAP}px"
		style:--bubble-max="{bubbleMax}px"
		style:--bar-w="{d.barW}px"
		style:--hair-in="{hairIn}px"
	>
		<Head {app} open={barOpen} height={headH} width={regrow ? d.pillW : barW} {regrow} {figure} {finished} />
		{#if showHair}
			<div class="hair-anchor" style:width="{d.pillW}px" style:height="{d.pillH}px">
				<Hair kind={faceState.hair} pillW={d.pillW} colour={colours.hair} open={barOpen} />
				<Headwear kind={faceState.headwear} pillW={d.pillW} working={app.busy && faceState.crestSway} shimmer={faceState.finishGlint ? finished : 0} />
			</div>
		{/if}
		{#if showFace}
			<div class="hair-anchor" style:width="{d.pillW}px" style:height="{d.pillH}px">
				<FaceParts mustache={faceState.mustache} beard={faceState.beard} pillW={d.pillW} pillH={d.pillH} mustacheColour={colours.mustache} beardColour={colours.beard} />
			</div>
		{/if}

		{#if inStrip}
			<div class="strip" bind:offsetWidth={stripW}><Meta {app} look="pills" /></div>
		{/if}

		{#key corner}
		{#if showBubble}
			<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
			<div
				class="bubbles"
				style:width="{barW}px"
				bind:offsetHeight={bubbleH}
				onclick={onBubbleClick}
				onpointerenter={() => app.holdBubble(true)}
				onpointerleave={() => app.holdBubble(false)}
				in:pop|global={{ y: above ? 10 : -10, duration: 280, delay: open ? 40 : 0 }}
				out:fly={{ y: above ? 4 : -4, duration: regrow ? 0 : ms(140), easing: cubicIn }}
			>
				{#if showChips}
					<div class="chips" bind:offsetHeight={chipsH}>
						{#if attached}<Attachments {app} bind:peek={peekH} />{/if}
						{#if metaInRow}<div class="float-meta"><Meta {app} look="merged" /></div>{/if}
					</div>
				{/if}
				{#if open && app.showsStatus}
					<div class="bubble pad scroll"><Status {app} /></div>
				{:else if transcript}
					<div class="bubble transcript" onwheel={transcriptWheel}><TranscriptList {app} items={app.transcript} /></div>
				{:else if showReply && app.reply}
					<div class="bubble reply-box" class:resting={!open}><ReplyBubble {app} reply={app.reply} max={bubbleMax - (showChips ? chipsH + 6 : 0)} bind:browsing /></div>
				{/if}
				{#if app.toast}
					<div class="bubble toast" role="status" in:pop={{ y: above ? 6 : -6, duration: 240 }}>
						<span>{app.toast.text}</span>
						{#if app.toast.action}
							<button type="button" onclick={app.toast.action.run}>{app.toast.action.label}</button>
						{/if}
					</div>
				{/if}
			</div>
		{/if}
		{/key}

		<!-- Over any reply/transcript below (never hiding chips), and beneath hotkey hints. -->
		{#if showSlash && app.slashTrigger}
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<div
				class="bubble slash-bubble"
				style:width="{barW}px"
				style:--chips-offset="{chipsOffset}px"
				bind:offsetHeight={slashH}
				onpointerenter={() => app.holdBubble(true)}
				onpointerleave={() => app.holdBubble(false)}
				in:pop={{ y: above ? 6 : -6, duration: 160, from: 0.96 }}
				out:fly={{ duration: ms(90), opacity: 0 }}
			>
				<SlashMenu
					trigger={app.slashTrigger}
					activeIndex={app.activeSlashIndex}
					maxHeight={Math.max(140, bubbleMax - chipsOffset)}
					busy={app.busy}
					onhover={(index) => (app.slashIndex = index)}
					onpick={(item) => app.pickSlashCandidate(item, item.submitOnEnter ? "enter" : "complete")}
				/>
			</div>
		{/if}

		<!-- Over the bubble, not in its column: the chat keeps its size while the hints show. -->
		{#if showHints && app.settings}
			<div
				class="bubble hint-bubble"
				bind:offsetHeight={hintH}
				in:pop={{ y: above ? 6 : -6, duration: 200, from: 0.94 }}
				out:fly={{ duration: ms(90), opacity: 0 }}
			>
				<HotkeyHints settings={app.settings} />
			</div>
		{/if}
	</div>
</div>

<style>
	:global(html),
	:global(body) {
		background: transparent;
		/* clip, not hidden: a hidden page can still be scrolled, and dragging a text selection
		   past the edge would auto-scroll it, sliding the bar inside the window. */
		overflow: clip;
	}
	.root {
		width: 100%;
		height: 100%;
	}
	/* The stage is pinned to the window corner the pill is in, so a window that is only as big as
	   the pill (outside Windows) still shows the pill. */
	.stage {
		position: fixed;
		/* Its own stacking context, so the back hair (z-index -1) sits behind the pill and no further. */
		isolation: isolate;
		top: 0;
		left: 0;
		/* Long hair's room past the pill's outer side: the window is that much wider. */
		margin-left: var(--side);
	}
	.stage.right {
		left: auto;
		right: 0;
		margin-left: 0;
		margin-right: var(--side);
	}
	.stage.above {
		top: auto;
		bottom: 0;
	}
	/* The pill sits the strip's height in from the stage's edge: the strip is on its far side. */
	.stage :global(.head) {
		top: var(--strip);
		left: 0;
	}
	.stage.right :global(.head) {
		left: auto;
		right: 0;
	}
	.stage.above :global(.head) {
		top: auto;
		bottom: var(--strip);
	}
	/* The hair's box is the pill's: the hair sits on its top edge. */
	.hair-anchor {
		position: absolute;
		top: var(--strip);
		left: 0;
		pointer-events: none;
	}
	.right .hair-anchor {
		left: auto;
		right: 0;
	}
	.above .hair-anchor {
		top: auto;
		bottom: var(--strip);
	}
	/* The meter and thinking level while you type, over the bar's eyes end (under it, low on the
	   screen). */
	.strip {
		position: absolute;
		top: var(--chips);
		left: 0;
	}
	.right .strip {
		left: auto;
		right: 0;
	}
	.above .strip {
		top: auto;
		bottom: var(--chips);
	}
	.bubbles {
		position: absolute;
		/* Over long hair that falls past the pill. */
		z-index: 3;
		top: var(--gap);
		left: 0;
		display: flex;
		flex-direction: column;
		gap: 6px;
		max-height: var(--bubble-max);
		/* Bubbles grow out of the corner the eyes are in. */
		transform-origin: 0 0;
		transition: width 260ms cubic-bezier(0.22, 1, 0.36, 1);
	}
	.right .bubbles {
		left: auto;
		right: 0;
		transform-origin: 100% 0;
	}
	.above .bubbles {
		top: auto;
		bottom: var(--gap);
		flex-direction: column-reverse;
		transform-origin: 0 100%;
	}
	.right.above .bubbles {
		transform-origin: 100% 100%;
	}
	/* Attachments at the start; with no strip, the meter and thinking level at the end. The
	   selection shrinks first (to its minimum); only past that does the meter wrap. */
	.chips {
		position: relative;
		z-index: 2;
		flex: none;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 6px;
		min-width: 0;
	}
	.chips > :global(.attachments) {
		flex: 1 1 0;
		min-width: auto;
		max-width: 100%;
	}
	.float-meta {
		flex: none;
		margin-left: auto;
	}
	/* Translucent and rounded, apart from the pill: the reply sits over whatever is behind. No
	   outline, like the pill. */
	.bubble {
		min-height: 0;
		border-radius: 18px; /* BUBBLE_RADIUS in stage.ts */
		background: rgb(var(--surface-rgb) / 0.88);
		overflow-wrap: anywhere;
	}
	.pad {
		padding: 12px 16px 14px;
	}
	.scroll {
		flex: 0 1 auto;
		overflow-y: auto;
	}
	.reply-box {
		flex: none;
		overflow: hidden;
	}
	.resting {
		cursor: pointer;
	}
	.transcript {
		height: var(--bubble-max);
		display: flex;
		flex-direction: column;
		overflow: hidden;
	}
	/* The hints hug the eyes' side rather than spanning the bar, and sit on top of whatever the
	   bubble shows. Opaque, so the chat underneath doesn't read through the keys. */
	.hint-bubble {
		position: absolute;
		z-index: 4;
		top: var(--gap);
		left: 0;
		max-width: var(--bar-w);
		max-height: var(--bubble-max);
		overflow: hidden;
		background: rgb(var(--surface-rgb));
		transform-origin: 0 0;
	}
	.right .hint-bubble {
		left: auto;
		right: 0;
		transform-origin: 100% 0;
	}
	.above .hint-bubble {
		top: auto;
		bottom: var(--gap);
		transform-origin: 0 100%;
	}
	.right.above .hint-bubble {
		transform-origin: 100% 100%;
	}
	.slash-bubble {
		position: absolute;
		z-index: 3;
		top: calc(var(--gap) + var(--chips-offset, 0px));
		left: 0;
		max-height: calc(var(--bubble-max) - var(--chips-offset, 0px));
		overflow: hidden;
		background: rgb(var(--surface-rgb));
		border: 1px solid rgb(var(--ink) / 0.1);
		box-shadow: 0 8px 24px rgb(0 0 0 / 0.24);
		transform-origin: 0 0;
	}
	.right .slash-bubble {
		left: auto;
		right: 0;
		transform-origin: 100% 0;
	}
	.above .slash-bubble {
		top: auto;
		bottom: calc(var(--gap) + var(--chips-offset, 0px));
		transform-origin: 0 100%;
	}
	.right.above .slash-bubble {
		transform-origin: 100% 100%;
	}
	.toast {
		flex: none;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 8px 10px 8px 16px;
		color: var(--muted);
		font-size: 13px;
	}
	.toast button {
		flex: none;
		min-height: 28px;
		border: 0;
		background: none;
		color: var(--accent);
		cursor: pointer;
		font-weight: 600;
	}

	/* The browser preview: a stand-in desktop with the stage outlined faintly. */
	.framed {
		position: relative;
		background:
			radial-gradient(circle at 20% 15%, #2d4057 0, transparent 45%),
			radial-gradient(circle at 80% 70%, #4b3a52 0, transparent 50%),
			#1b2230;
	}
	.framed .stage {
		position: absolute;
		top: 64px;
		left: 64px;
	}
	.framed .stage.right {
		left: auto;
		right: 64px;
	}
	.framed .stage.above {
		top: auto;
		bottom: 64px;
	}
</style>
