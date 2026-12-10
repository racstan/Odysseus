<script lang="ts">
	// Settings > Appearance > Look (SPEC §4): the theme, the skin, then hair, eyebrows, eyelashes, eye colour,
	// nose, mouth, mustache and beard, under a preview of the pill on the chosen theme that shows
	// each pick at once. Every part has its own colour (the nose and mouth take the eye colour). The
	// preview is a still pill (nothing loops here); buttons under it show it with a few moods.
	import {
		type Appearance,
		AVATAR_LABELS,
		AVATAR_ORDER,
		BUILD_LABELS,
		BUILD_ORDER,
		OUTFIT_IDS,
		OUTFIT_LABELS,
		HEAD_PART_LABELS,
		HEAD_PARTS,
		HEAD_SIZE,
		HEAD_SIZE_AUTO,
		PILL_HEADWEAR_IDS,
		BEARD_IDS,
		BEARD_LABELS,
		BROW_IDS,
		BROW_LABELS,
		customColourOf,
		DEFAULT_FACE,
		DEFAULT_THEME,
		GREEK_LOOK,
		HEADWEAR_IDS,
		HEADWEAR_LABELS,
		isGreekLook,
		EYE_COLOUR_IDS,
		EYE_COLOUR_LABELS,
		type EyeColourId,
		FIXED_COLOURS,
		HAIR_COLOURS,
		HAIR_IDS,
		HAIR_LABELS,
		isHexColour,
		LASH_IDS,
		LASH_LABELS,
		MOUTH_IDS,
		MOUTH_LABELS,
		MUSTACHE_IDS,
		MUSTACHE_LABELS,
		NOSE_IDS,
		NOSE_LABELS,
		partColours,
		restingTint,
		SKIN_TONES,
		THEME_IDS,
		THEMES,
		themeOf,
		themeStyle,
		type ThemeId,
	} from "../appearance.ts";
	import type { Settings } from "../settings.ts";
	import { SIZES } from "../../main/stage.ts";
	import { beardBelow, hairAbove, lookReach } from "./addons.ts";
	import Eyes from "./Eyes.svelte";
	import FaceParts from "./FaceParts.svelte";
	import Hair from "./Hair.svelte";
	import Headwear from "./Headwear.svelte";
	import Switch from "../Switch.svelte";
	import HumanHead from "./HumanHead.svelte";
	import FullBody from "./FullBody.svelte";
	import { headHeightFor } from "./headArt.ts";
	import { BODY_VIEW, figureFor, poseFor } from "./bodyArt.ts";
	import { HEAD_VIEW } from "./headArt.ts";
	import type { EyeState } from "./look.ts";

	let {
		eyes,
		appearance,
		oneyes,
		onchange,
	}: {
		eyes: Settings["eyes"];
		appearance: Appearance;
		oneyes: (patch: Partial<Settings["eyes"]>) => void;
		onchange: (patch: Partial<Appearance>) => void;
	} = $props();

	/** The pill at the size chosen in Settings > Appearance > Size, as it is on screen. */
	const d = $derived(SIZES[eyes.size] ?? SIZES.small);

	const theme = $derived(themeOf(eyes.theme));
	const inks = $derived(partColours(appearance));
	const tint = $derived(restingTint("medium", eyes.eyeColour, eyes.customColour));
	const customValue = $derived(customColourOf(eyes.customColour));
	const swatch = (id: Exclude<EyeColourId, "level" | "custom">) => FIXED_COLOURS[id];
	/** The automatic lash and brow colour on this theme, for the Auto chip. */
	const autoInk = $derived(partColours({ ...appearance, lashColour: null, browColour: null }).lashes);
	/** The look shown in the preview, to see how the mouth, nose and brows move with a mood. */
	const TRY: { state: EyeState; label: string }[] = [
		{ state: "idle", label: "Resting" },
		{ state: "happy", label: "Happy" },
		{ state: "laughing", label: "Laughing" },
		{ state: "surprised", label: "Surprised" },
		{ state: "sad", label: "Sad" },
		{ state: "angry", label: "Angry" },
		{ state: "disgusted", label: "Disgusted" },
		{ state: "thinking", label: "Thinking" },
	];
	let mood = $state<EyeState>("idle");
	/** Any of the human figures (head, eyes only, full body): they share the head's parts. */
	const head = $derived(appearance.avatar !== "pill");
	const kind = $derived(appearance.avatar === "pill" ? "head" : appearance.avatar);
	const headPx = $derived(headHeightFor(appearance.headSize, eyes.size, HEAD_SIZE_AUTO));
	/** The preview keeps a tall full body to the page's height; on screen it is full size. */
	const PREVIEW_MAX = 300;
	const previewPx = $derived(kind === "body" ? Math.min(headPx, (PREVIEW_MAX * HEAD_VIEW.h) / BODY_VIEW.h) : headPx);
	const geo = $derived(figureFor(kind, previewPx));
	const greek = $derived(isGreekLook(theme, appearance));
	/** "Use the Greek look": the helmet, a short dark curly beard and the Aegean theme; the rest stays. */
	function useGreekLook() {
		oneyes({ theme: DEFAULT_THEME });
		onchange({ ...GREEK_LOOK });
	}
</script>

{#snippet styles<T extends string>(title: string, ids: readonly T[], labels: Record<T, string>, value: T, pick: (id: T) => void)}
	{@const labelId = `${title.toLowerCase()}-style`}
	<div class="block">
		<span class="title" id={labelId}>{title}</span>
		<div class="swatches" role="radiogroup" aria-labelledby={labelId}>
			{#each ids as id (id)}
				<button type="button" role="radio" aria-checked={value === id} class="chipbtn text" class:on={value === id} onclick={() => pick(id)}>{labels[id]}</button>
			{/each}
		</div>
	</div>
{/snippet}

<!-- A colour row: the swatches, an optional "follow" chip for null (`follow` names it), and a picker. -->
{#snippet colours(title: string, value: string | null, shown: string, pick: (hex: string | null) => void, follow: { label: string; colour: string } | null)}
	{@const labelId = `${title.toLowerCase().replace(/\s+/g, "-")}-colour`}
	<div class="colour-row">
		<span class="sub" id={labelId}>{title} colour</span>
		<div class="swatches" role="radiogroup" aria-labelledby={labelId}>
			{#if follow}
				<button type="button" role="radio" aria-checked={value === null} class="chipbtn" class:on={value === null} onclick={() => pick(null)}>
					<span class="chip" style:background={follow.colour}></span>
					{follow.label}
				</button>
			{/if}
			{#each HAIR_COLOURS as c (c.hex)}
				<button type="button" role="radio" aria-checked={value === c.hex} aria-label={c.label} title={c.label} class="dot-btn" class:on={value === c.hex} onclick={() => pick(c.hex)}>
					<span class="chip" style:background={c.hex}></span>
				</button>
			{/each}
			<label class="chipbtn" class:on={value !== null && !HAIR_COLOURS.some((c) => c.hex === value)}>
				<input type="color" aria-label="Custom {title.toLowerCase()} colour" value={shown.toLowerCase()} oninput={(e) => isHexColour(e.currentTarget.value) && pick(e.currentTarget.value.toUpperCase())} />
				Custom
			</label>
		</div>
	</div>
{/snippet}

<div class="appearance">
	<!-- The chosen theme on the preview only: the Settings page itself follows the OS scheme. -->
	<div class="preview" style={themeStyle(theme, true)} style:padding-top="{head ? 12 : hairAbove(d.pillW)}px" style:padding-bottom="{head ? 12 : Math.max(beardBelow(d.pillW), lookReach(appearance.hair, appearance.headwear, d.pillW).down - d.pillH)}px">
		{#if head}
			{#snippet humanEyes()}
				<Eyes human expression={mood} {tint} eyeSize={geo.eyeSize} spacing={geo.spacing} {theme} face={false} lashes="none" brows={appearance.headBrows ? "thick" : "none"} browColour="#3A2618" mouth="none" nose="none" mustache="none" skin={null} />
			{/snippet}
			<div class="head-preview" role="img" aria-label="Preview of {AVATAR_LABELS[appearance.avatar].toLowerCase()} with the chosen parts" style:width="{geo.width}px" style:height="{geo.height}px">
				{#if geo.body}
					<FullBody geo={geo.body} build={appearance.bodyBuild} outfit={appearance.bodyOutfit} pose={poseFor(mood, false)} headwear={appearance.headwear} hair={appearance.headHair} beard={appearance.headBeard} mustache={appearance.headMustache} blush={appearance.headBlush} skin={appearance.skin} mouth={appearance.mouth} expression={mood} eyeLayer={humanEyes} />
				{:else if geo.head}
					<HumanHead geo={geo.head} headwear={appearance.headwear} hair={appearance.headHair} beard={appearance.headBeard} mustache={appearance.headMustache} blush={appearance.headBlush} skin={appearance.skin} mouth={appearance.mouth} expression={mood} eyeLayer={humanEyes} />
				{:else}
					<div class="eyes-only" style:left="{geo.eyes.x}px" style:top="{geo.eyes.y}px">{@render humanEyes()}</div>
				{/if}
			</div>
		{:else}
		<div class="pill" role="img" aria-label="Preview of Odysseus with the chosen hair, eyes and face" style:width="{d.pillW}px" style:height="{d.pillH}px">
			<Eyes expression={mood} {tint} eyeSize={d.eye} spacing={d.spacing} {theme} lashes={appearance.lashes} brows={appearance.brows} lashColour={appearance.lashColour} browColour={appearance.browColour} mouth={appearance.mouth} nose={appearance.nose} mustache={appearance.mustache} skin={appearance.skin} />
			<Hair kind={appearance.hair} pillW={d.pillW} colour={inks.hair} />
			<Headwear kind={appearance.headwear} pillW={d.pillW} />
			<FaceParts mustache={appearance.mustache} beard={appearance.beard} pillW={d.pillW} pillH={d.pillH} mustacheColour={inks.mustache} beardColour={inks.beard} />
		</div>
		{/if}
		<div class="sample" aria-hidden="true">
			<span class="bubble">Hello, this is how replies look.</span>
		</div>
	</div>
	<!-- Outside the preview: the preview carries the chosen theme's colours, these follow the page. -->
	<div class="try" role="radiogroup" aria-label="Show the preview with a mood">
		{#each TRY as t (t.state)}
			<button type="button" role="radio" aria-checked={mood === t.state} class="chipbtn text small" class:on={mood === t.state} onclick={() => (mood = t.state)}>{t.label}</button>
		{/each}
	</div>

	{@render styles("Avatar style", AVATAR_ORDER, AVATAR_LABELS, appearance.avatar, (avatar) => onchange({ avatar }))}
	{#if appearance.avatar === "body"}
		{@render styles("Build", BUILD_ORDER, BUILD_LABELS, appearance.bodyBuild, (bodyBuild) => onchange({ bodyBuild }))}
		{@render styles("Outfit", OUTFIT_IDS, OUTFIT_LABELS, appearance.bodyOutfit, (bodyOutfit) => onchange({ bodyOutfit }))}
	{/if}
	{#if head}
		<div class="block">
			<span class="title" id="head-size-label">{kind === "eyes" ? "Size" : "Head size"}</span>
			<div class="size-row">
				<input type="range" aria-labelledby="head-size-label" min={HEAD_SIZE.min} max={HEAD_SIZE.max} step="2" value={headPx} oninput={(e) => onchange({ headSize: Number(e.currentTarget.value) })} />
				<span class="sub">{headPx} px</span>
				<button type="button" class="chipbtn text small" class:on={appearance.headSize === null} aria-pressed={appearance.headSize === null} onclick={() => onchange({ headSize: null })}>Match the bar</button>
			</div>
			<p class="note">Any size you like: {kind === "body" ? "the body grows with the head" : kind === "eyes" ? "the eyes keep their proportions" : "the head keeps its proportions"}, and the window makes room for all of it.</p>
		</div>
		<div class="block">
			<span class="title">Parts</span>
			{#each HEAD_PARTS as part (part)}
				<div class="touch">
					<span class="sub">{HEAD_PART_LABELS[part]}</span>
					<Switch label={HEAD_PART_LABELS[part]} checked={appearance[part]} onchange={(on) => onchange({ [part]: on })} />
				</div>
			{/each}
		</div>
	{/if}

	<div class="block greek">
		<button type="button" class="btn" disabled={greek} onclick={useGreekLook}>Use the Greek look</button>
		<p class="note">{greek ? "This is the Greek look: a bronze helmet, a short dark curly beard and the Aegean theme." : "A bronze helmet, a short dark curly beard and the Aegean theme. Everything else stays as it is."}</p>
	</div>

	<div class="block">
		<span class="title" id="theme-label">Theme</span>
		<div class="swatches" role="radiogroup" aria-labelledby="theme-label">
			{#each THEME_IDS as id (id)}
				{@const t = THEMES[id]}
				<button type="button" role="radio" aria-checked={eyes.theme === id} class="chipbtn" class:on={eyes.theme === id} onclick={() => oneyes({ theme: id satisfies ThemeId })}>
					<span class="chip theme" style:background="linear-gradient(to bottom, {t.hi}, {t.lo})" style:border-color={t.light ? "rgb(20 30 50 / 0.3)" : t.accent}>
						<span class="dot" style:background={t.accent}></span>
					</span>
					{t.label}
				</button>
			{/each}
		</div>
	</div>

	<div class="block">
		<span class="title" id="skin-label">Skin</span>
		<div class="swatches" role="radiogroup" aria-labelledby="skin-label">
			<button type="button" role="radio" aria-checked={appearance.skin === null} class="chipbtn" class:on={appearance.skin === null} onclick={() => onchange({ skin: null })}>
				<span class="chip" style:background="linear-gradient(to bottom, {DEFAULT_FACE.hi}, {DEFAULT_FACE.lo})"></span>
				Classic
			</button>
			{#each SKIN_TONES as c (c.hex)}
				<button type="button" role="radio" aria-checked={appearance.skin === c.hex} aria-label={c.label} title={c.label} class="dot-btn" class:on={appearance.skin === c.hex} onclick={() => onchange({ skin: c.hex })}>
					<span class="chip" style:background={c.hex}></span>
				</button>
			{/each}
			<label class="chipbtn" class:on={appearance.skin !== null && !SKIN_TONES.some((c) => c.hex === appearance.skin)}>
				<input type="color" aria-label="Custom skin tone" value={(appearance.skin ?? SKIN_TONES[2].hex).toLowerCase()} oninput={(e) => isHexColour(e.currentTarget.value) && onchange({ skin: e.currentTarget.value.toUpperCase() })} />
				Custom
			</label>
		</div>
		<p class="note">{head ? "The head's skin. Classic gives the head a warm tan." : "A face in this tone fills the pill behind the eyes. Classic is Odysseus' dark face."} The theme never changes the face, only the bar and bubbles.</p>
	</div>

	<!-- Every part on one page, in the order they sit on the face, top to bottom. -->
		{@render styles("Headwear", head ? HEADWEAR_IDS : PILL_HEADWEAR_IDS, HEADWEAR_LABELS, appearance.headwear, (headwear) => onchange({ headwear }))}
		{#snippet touch(title: string, desc: string, checked: boolean, set: (on: boolean) => void)}
			<div class="touch">
				<div><span class="sub">{title}</span><span class="note">{desc}</span></div>
				<Switch label={title} {checked} onchange={set} />
			</div>
		{/snippet}
		<div class="block">
			<span class="title">Greek touches</span>
			{@render touch("Crest sways while working", "The helmet's crest moves a little while Hermes works.", appearance.crestSway, (crestSway) => onchange({ crestSway }))}
			{@render touch("Glint when a task finishes", "A gold glint runs across the headwear once.", appearance.finishGlint, (finishGlint) => onchange({ finishGlint }))}
			{@render touch("Greek-key border", "A thin meander band under the Settings and History headers.", appearance.greekKey, (greekKey) => onchange({ greekKey }))}
		</div>
		{#if !head}
		{@render styles("Hair", HAIR_IDS, HAIR_LABELS, appearance.hair, (hair) => onchange({ hair }))}
		{@render colours("Hair", appearance.hairColour, appearance.hairColour, (hex) => onchange({ hairColour: hex ?? appearance.hairColour }), null)}
		{@render styles("Eyebrows", BROW_IDS, BROW_LABELS, appearance.brows, (brows) => onchange({ brows }))}
		{#if appearance.brows !== "none"}
			{@render colours("Eyebrow", appearance.browColour, inks.brows, (hex) => onchange({ browColour: hex }), { label: "Auto", colour: autoInk })}
		{/if}
		{@render styles("Eyelashes", LASH_IDS, LASH_LABELS, appearance.lashes, (lashes) => onchange({ lashes }))}
		{#if appearance.lashes !== "none"}
			{@render colours("Eyelash", appearance.lashColour, inks.lashes, (hex) => onchange({ lashColour: hex }), { label: "Auto", colour: autoInk })}
		{/if}
		{/if}
		<div class="block">
			<span class="title" id="colour-label">Eye colour</span>
			<div class="swatches" role="radiogroup" aria-labelledby="colour-label">
				<button type="button" role="radio" aria-checked={eyes.eyeColour === "level"} class="chipbtn" class:on={eyes.eyeColour === "level"} onclick={() => oneyes({ eyeColour: "level" })}>
					<span class="chip rainbow"></span>
					{EYE_COLOUR_LABELS.level}
				</button>
				{#each EYE_COLOUR_IDS.filter((id) => id !== "level" && id !== "custom") as id (id)}
					<button type="button" role="radio" aria-checked={eyes.eyeColour === id} class="chipbtn" class:on={eyes.eyeColour === id} onclick={() => oneyes({ eyeColour: id })}>
						<span class="chip" style:background={swatch(id as Exclude<EyeColourId, "level" | "custom">)}></span>
						{EYE_COLOUR_LABELS[id]}
					</button>
				{/each}
				<label class="chipbtn" class:on={eyes.eyeColour === "custom"}>
					<input type="color" aria-label="Custom eye colour" value={customValue.toLowerCase()} oninput={(e) => oneyes({ eyeColour: "custom", customColour: customColourOf(e.currentTarget.value) })} />
					Custom
				</label>
			</div>
			<p class="note">{head ? "On the head the eyes stay dark; the colour only tints the iris a little." : "Listening, thinking, error and the other state colours stay as they are; this sets the resting colour."}</p>
		</div>
		{#if !head}
		{@render styles("Nose", NOSE_IDS, NOSE_LABELS, appearance.nose, (nose) => onchange({ nose }))}
		{/if}
		{@render styles("Mouth", MOUTH_IDS, MOUTH_LABELS, appearance.mouth, (mouth) => onchange({ mouth }))}
		<p class="note">{head ? "The mouth is drawn in a soft lip colour and changes with every mood." : "The nose and mouth are drawn in the eye colour and change with every mood."} Try one with the buttons under the preview.</p>
		{#if !head}
		{@render styles("Mustache", MUSTACHE_IDS, MUSTACHE_LABELS, appearance.mustache, (mustache) => onchange({ mustache }))}
		{#if appearance.mustache !== "none"}
			{@render colours("Mustache", appearance.mustacheColour, inks.mustache, (hex) => onchange({ mustacheColour: hex }), { label: "Same as hair", colour: appearance.hairColour })}
		{/if}
		{@render styles("Beard", BEARD_IDS, BEARD_LABELS, appearance.beard, (beard) => onchange({ beard }))}
		{#if appearance.beard !== "none"}
			{@render colours("Beard", appearance.beardColour, inks.beard, (hex) => onchange({ beardColour: hex }), { label: "Same as hair", colour: appearance.hairColour })}
		{/if}
		{/if}
</div>

<style>
	.head-preview {
		flex: none;
		position: relative;
	}
	/* On their own, over any desktop: a soft light halo keeps the dark brows and outline readable. */
	.eyes-only {
		position: absolute;
		filter: drop-shadow(0 0 1.5px rgb(255 255 255 / 0.6)) drop-shadow(0 1px 2px rgb(0 0 0 / 0.25));
	}
	.size-row {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.size-row input {
		flex: 1;
	}
	.appearance {
		display: grid;
		gap: 14px;
		padding: 16px;
	}
	.preview {
		/* Its own stacking context, so the back hair sits behind the pill, not behind this panel. */
		isolation: isolate;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 16px;
		flex-wrap: wrap;
	}
	.try {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: 6px;
	}
	.chipbtn.small {
		padding: 3px 9px;
		font-size: 12px;
	}
	.bubble {
		display: inline-block;
		padding: 10px 14px;
		border-radius: 18px;
		background: rgb(var(--surface-rgb) / 0.88);
		border: 1px solid var(--line);
		color: var(--text);
		font-size: 13px;
	}
	.pill {
		position: relative;
		display: grid;
		place-items: center;
		border-radius: 999px;
		background: radial-gradient(ellipse 72% 72% at 50% 28%, var(--face-hi), var(--face-lo));
		box-shadow: inset 0 0 0 1px var(--rim);
	}
	.block,
	.colour-row {
		display: grid;
		gap: 8px;
	}
	.colour-row {
		margin-top: -4px;
		padding-left: 12px;
		border-left: 2px solid var(--line);
	}
	.title {
		font-size: 13px;
		font-weight: 600;
	}
	.sub {
		font-size: 12px;
		color: var(--muted);
	}
	.swatches {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 8px;
	}
	.chipbtn {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 32px;
		padding: 0 12px 0 6px;
		border-radius: 999px;
		border: 1px solid var(--line-strong);
		background: rgb(var(--ink) / 0.04);
		color: var(--text);
		font-size: 12.5px;
		cursor: pointer;
	}
	.chipbtn.text {
		padding: 0 13px;
	}
	.chipbtn.on,
	.dot-btn.on {
		border-color: var(--accent);
		box-shadow: 0 0 0 1px var(--accent);
	}
	.dot-btn {
		display: grid;
		place-items: center;
		width: 32px;
		height: 32px;
		padding: 0;
		border-radius: 50%;
		border: 1px solid var(--line-strong);
		background: rgb(var(--ink) / 0.04);
		cursor: pointer;
	}
	.chip {
		width: 20px;
		height: 20px;
		border-radius: 50%;
		border: 1px solid var(--line-strong);
		flex: none;
	}
	.chip.theme {
		position: relative;
	}
	.chip .dot {
		position: absolute;
		inset: 6px;
		border-radius: 50%;
	}
	.rainbow {
		background: conic-gradient(#c4ffe8, #5ef6f0, #3cc6ff, #7c7cff, #c4ffe8);
	}
	input[type="color"] {
		width: 20px;
		height: 20px;
		padding: 0;
		border: 1px solid var(--line-strong);
		border-radius: 50%;
		background: none;
		cursor: pointer;
	}
	input[type="color"]::-webkit-color-swatch-wrapper {
		padding: 0;
	}
	input[type="color"]::-webkit-color-swatch {
		border: 0;
		border-radius: 50%;
	}
	/* Greek touches: a label and its switch on each line. */
	.touch {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 4px 0;
	}
	.touch > div {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.touch .note {
		margin: 0;
	}
	/* "Use the Greek look": one button in the accent's bronze-gold, above the theme. */
	.greek {
		display: flex;
		align-items: center;
		gap: 12px;
	}
	.greek .btn {
		flex: none;
		height: 32px;
		padding: 0 14px;
		border-radius: 7px;
		border: 1px solid #b07f3a;
		background: linear-gradient(to bottom, #e9c47a, #c08a3e);
		color: #241505;
		font-size: 12.5px;
		font-weight: 600;
		cursor: pointer;
	}
	.greek .btn:disabled {
		opacity: 0.5;
		cursor: default;
	}
	.greek .note {
		margin: 0;
	}
	.note {
		margin: 0;
		color: var(--faint);
		font-size: 11.5px;
	}
</style>
