// Themes and eye colour (SPEC §4). Pure logic: no DOM, so it is tested directly. The DOM side
// (setting the variables on <html>) is in appearance.svelte.ts.
import type { ThinkingLevel } from "./protocol.ts";
import { TINTS } from "./eyes/look.ts";

export const THEME_IDS = ["midnight", "graphite", "snow", "ocean", "rose", "forest", "aegean"] as const;
export type ThemeId = (typeof THEME_IDS)[number];

export const EYE_COLOUR_IDS = ["level", "cyan", "lime", "amber", "pink", "violet", "white", "custom"] as const;
export type EyeColourId = (typeof EYE_COLOUR_IDS)[number];

/** New installs (and looks never changed) start on Aegean; Midnight stays the theme with no variables of its own. */
export const DEFAULT_THEME: ThemeId = "aegean";
export const DEFAULT_CUSTOM_COLOUR = "#5EF6F0";

/** The few colours a theme is made of; the rest of its variables are derived from these. */
export interface ThemeSpec {
	label: string;
	/** A light face: the eyes are darkened to stay visible on it. */
	light: boolean;
	hi: string;
	lo: string;
	panel: string;
	raised: string;
	text: string;
	muted: string;
	faint: string;
	accent: string;
	onAccent: string;
	error: string;
	/** Outline of the pill; "transparent" for none. */
	rim: string;
}

export const THEMES: Record<ThemeId, ThemeSpec> = {
	// Today's look. Its variables are the defaults in theme.css, so none are set for it.
	midnight: { label: "Midnight", light: false, hi: "#181b22", lo: "#07080c", panel: "#0c0e13", raised: "#151820", text: "#f4f1ea", muted: "#aaaeb9", faint: "#979daa", accent: "#5ef6f0", onAccent: "#041314", error: "#ff8b82", rim: "transparent" },
	graphite: { label: "Graphite", light: false, hi: "#2c2f36", lo: "#16181c", panel: "#1c1e23", raised: "#272a31", text: "#f3f2ef", muted: "#b9bdc6", faint: "#a6abb7", accent: "#8fe9f0", onAccent: "#041314", error: "#ff9a92", rim: "rgb(255 255 255 / 0.12)" },
	snow: { label: "Snow", light: true, hi: "#fbfcfe", lo: "#e4e9f1", panel: "#f3f5f9", raised: "#ffffff", text: "#1a1d24", muted: "#475062", faint: "#566074", accent: "#0b6e78", onAccent: "#ffffff", error: "#b3261e", rim: "rgb(20 30 50 / 0.18)" },
	ocean: { label: "Ocean", light: false, hi: "#17304a", lo: "#07131f", panel: "#0a1826", raised: "#12293c", text: "#eaf4fb", muted: "#a9c0d1", faint: "#95aec2", accent: "#6fd3ff", onAccent: "#04131c", error: "#ff9188", rim: "rgb(111 211 255 / 0.28)" },
	rose: { label: "Rose", light: false, hi: "#32192a", lo: "#14090f", panel: "#1a0e15", raised: "#2a1822", text: "#fbeff3", muted: "#d0b1bd", faint: "#bd9caa", accent: "#ff9ec0", onAccent: "#1a0610", error: "#ff9a8f", rim: "rgb(255 158 192 / 0.28)" },
	// The Greek look's default: sea-blue panels, a bronze rim and gold accents.
	aegean: { label: "Aegean", light: false, hi: "#1D4A6C", lo: "#0A2236", panel: "#0D2A41", raised: "#163B57", text: "#F5EFDF", muted: "#C9C8BC", faint: "#AEB6B5", accent: "#E5B85A", onAccent: "#1E1404", error: "#FF9A8F", rim: "rgb(205 150 76 / 0.6)" },
	forest: { label: "Forest", light: false, hi: "#183024", lo: "#08130c", panel: "#0c1810", raised: "#162b1e", text: "#eef6ee", muted: "#b1c6b4", faint: "#9cb2a0", accent: "#8fe6a0", onAccent: "#04140a", error: "#ff9a8f", rim: "rgb(143 230 160 / 0.28)" },
};

export function themeOf(id: string | undefined | null): ThemeId {
	return (THEME_IDS as readonly string[]).includes(id ?? "") ? (id as ThemeId) : DEFAULT_THEME;
}

/** The CSS variables a theme sets on <html>. Midnight sets none: theme.css holds its values. */
export function themeVars(id: ThemeId): Record<string, string> {
	return id === "midnight" ? {} : specVars(THEMES[id]);
}

/** Every variable of a theme spec, Midnight's too. */
function specVars(t: ThemeSpec): Record<string, string> {
	const ink = t.light ? "0 0 0" : "255 255 255";
	return {
		"--face-hi": t.hi,
		"--face-lo": t.lo,
		"--panel": t.panel,
		"--panel-raised": t.raised,
		"--text": t.text,
		"--muted": t.muted,
		"--faint": t.faint,
		"--accent": t.accent,
		"--focus": t.accent,
		"--on-accent": t.onAccent,
		"--error": t.error,
		"--on-error": t.light ? "#ffffff" : "#1a0605",
		"--ink": ink,
		"--surface-rgb": hexTriplet(t.panel),
		"--code-bg": t.light ? "rgb(0 0 0 / 0.06)" : "rgb(0 0 0 / 0.32)",
		"--menu": t.raised,
		"--rim": t.rim,
		"--field": t.light ? "#ffffff" : t.raised,
		"--nav": t.lo,
		"--line": `rgb(${ink} / ${t.light ? 0.12 : 0.1})`,
		"--line-strong": `rgb(${ink} / ${t.light ? 0.24 : 0.22})`,
		"--side": t.lo,
	};
}

/**
 * Inline style text for one theme, to preview it beside others (the gallery) or inside a page
 * that has a different palette (Settings' pill previews). `explicit` also spells out Midnight's
 * values, which otherwise come from theme.css and would be lost on a light page.
 */
export function themeStyle(id: ThemeId, explicit = false): string {
	return Object.entries(explicit ? specVars(THEMES[id]) : themeVars(id))
		.map(([k, v]) => `${k}:${v}`)
		.join(";");
}

// ── Settings and History: the OS colour scheme, not Odysseus' theme (SPEC §4) ──

/** The light palette of Settings and History, with the same structure as a theme. */
export const SYSTEM_LIGHT: ThemeSpec = {
	label: "Light",
	light: true,
	hi: "#fbfcfd",
	lo: "#e6e9ee",
	panel: "#f5f6f8",
	raised: "#ffffff",
	text: "#16181d",
	muted: "#4a505c",
	faint: "#5b6270",
	accent: "#0a6b74",
	onAccent: "#ffffff",
	error: "#b3261e",
	rim: "rgb(20 30 50 / 0.16)",
};

/**
 * The variables Settings and History set on <html> for the OS scheme. Dark sets none (theme.css and
 * each page's own tuning are the dark palette); light sets the light palette, which overrides that
 * tuning (inline styles win).
 */
export function systemVars(dark: boolean): Record<string, string> {
	if (dark) return {};
	return { ...specVars(SYSTEM_LIGHT), "--line": "rgb(0 0 0 / 0.1)", "--line-strong": "rgb(0 0 0 / 0.2)", "--knob": "#ffffff" };
}

// ── colour maths ──

const HEX = /^#[0-9a-f]{6}$/i;
export const isHexColour = (v: unknown): v is string => typeof v === "string" && HEX.test(v);

/** A good `#RRGGBB` (upper-cased) or the default. */
export function customColourOf(v: unknown): string {
	return isHexColour(v) ? v.toUpperCase() : DEFAULT_CUSTOM_COLOUR;
}

function rgb(hex: string): [number, number, number] {
	const n = Number.parseInt(hex.slice(1), 16);
	return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}
function hexTriplet(hex: string): string {
	return rgb(hex).join(" ");
}
function toHex(c: [number, number, number]): string {
	return `#${c.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("").toUpperCase()}`;
}

/** WCAG relative luminance of `#RRGGBB`. */
export function luminance(hex: string): number {
	const [r, g, b] = rgb(hex).map((v) => {
		const s = v / 255;
		return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
	}) as [number, number, number];
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio of two `#RRGGBB` colours, 1–21. */
export function contrast(a: string, b: string): number {
	const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
	return (hi + 0.05) / (lo + 0.05);
}

/** Darkens `colour` toward black, keeping its hue, until it has `min` contrast with `face`. */
export function darkenFor(colour: string, face: string, min = 3): string {
	if (!isHexColour(colour) || !isHexColour(face)) return colour;
	const c = rgb(colour);
	for (let k = 1; k >= 0; k -= 0.04) {
		const out = toHex([c[0] * k, c[1] * k, c[2] * k]);
		if (contrast(out, face) >= min) return out;
	}
	return "#000000";
}

/** Natural human skin tones, light to deep (Settings > Appearance > Skin); any `#RRGGBB` is allowed through the picker. */
export const SKIN_TONES = [
	{ label: "Porcelain", hex: "#F7DCC9" },
	{ label: "Ivory", hex: "#EFC9AB" },
	{ label: "Sand", hex: "#DDAA83" },
	{ label: "Honey", hex: "#C68D62" },
	{ label: "Caramel", hex: "#A86E48" },
	{ label: "Bronze", hex: "#8A5636" },
	{ label: "Umber", hex: "#6A3F27" },
	{ label: "Ebony", hex: "#4B2C1C" },
] as const;

/**
 * The face is Odysseus' own and never follows the theme (the theme styles only the bar, bubbles and
 * windows). Without a skin tone it is today's dark face: Midnight's face colours, on every theme.
 */
export const DEFAULT_FACE = { hi: "#181B22", lo: "#07080C", edge: "#000000" } as const;

/** True when the face the eyes sit on is light: a light skin tone. The default face is dark. */
export function faceIsLight(skin: string | null | undefined): boolean {
	return isHexColour(skin) && luminance(skin) > 0.18;
}

/** The skin's gradient: a little lighter on top, deeper below, and a soft edge shade. */
export function skinInk(skin: string): { hi: string; lo: string; edge: string } {
	return { hi: mix(skin, "#FFFFFF", 0.12), lo: mix(skin, "#000000", 0.18), edge: mix(skin, "#000000", 0.35) };
}

/** The face's gradient: the skin tone's, or the default dark face. Never the theme's. */
export function faceInk(skin: string | null | undefined): { hi: string; lo: string; edge: string } {
	return isHexColour(skin) ? skinInk(skin) : DEFAULT_FACE;
}

/**
 * How an eye-coloured part (eyes, mouth, nose) is drawn on the face: on a skin tone it keeps its
 * colour while it stands out (contrast 3), else is darkened toward black on a light tone or
 * lightened toward white on a deep one until it does; on the default dark face, as it is. The
 * theme plays no part.
 */
export function onSkin(colour: string, skin: string | null | undefined): string {
	if (!isHexColour(skin)) return colour;
	if (!isHexColour(colour) || contrast(colour, skin) >= 3) return colour;
	if (luminance(skin) > 0.18) return darkenFor(colour, skin);
	// A deep tone: lighten toward white instead, keeping the hue.
	for (let k = 0.04; k <= 1; k += 0.04) {
		const out = mix(colour, "#FFFFFF", k);
		if (contrast(out, skin) >= 3) return out;
	}
	return "#FFFFFF";
}

/** How a colour is drawn on a theme's face: unchanged on dark faces, darkened on light ones. */
export function onFace(colour: string, theme: ThemeId): string {
	const t = THEMES[theme];
	return t.light ? darkenFor(colour, t.lo) : colour;
}

// Settings > Appearance (SPEC §4): every part off by default except the mouth; an unknown style reads as "none" (the mouth and nose: as their default).
export const LASH_IDS = ["none", "feminine", "masculine"] as const;
export type LashId = (typeof LASH_IDS)[number];
export const BROW_IDS = ["none", "soft", "natural", "thick", "arched"] as const;
export type BrowId = (typeof BROW_IDS)[number];
export const HAIR_IDS = ["none", "tuft", "bangs", "bun", "curly", "spiky", "swept", "sidebangs", "bob", "long", "waves", "ponytail", "pigtails"] as const;
export type HairId = (typeof HAIR_IDS)[number];
export const MUSTACHE_IDS = ["none", "classic", "handlebar", "pencil", "walrus"] as const;
export type MustacheId = (typeof MUSTACHE_IDS)[number];
export const BEARD_IDS = ["none", "stubble", "goatee", "chinstrap", "full", "curly"] as const;
export type BeardId = (typeof BEARD_IDS)[number];
/** Worn over the hair: a bronze Greek war helmet with a red crest, a laurel wreath, a felt
 * traveller's cap (the pilos, on the head only), or nothing. */
export const HEADWEAR_IDS = ["none", "helmet", "laurel", "pilos"] as const;
export type HeadwearId = (typeof HEADWEAR_IDS)[number];
export const HEADWEAR_LABELS: Record<HeadwearId, string> = { none: "None", helmet: "Greek helmet", laurel: "Laurel wreath", pilos: "Traveller's cap" };
/** The pill has no pilos: these are its headwear choices. */
export const PILL_HEADWEAR_IDS = ["none", "helmet", "laurel"] as const satisfies readonly HeadwearId[];

/** The avatar style: the classic pill with glowing eyes (the default), a cute human head, just its
 * eyes, or the head on a cute full body. The first is what anything unknown reads as. */
export const AVATAR_IDS = ["pill", "head", "eyes", "body"] as const;
export type AvatarId = (typeof AVATAR_IDS)[number];
/** The order Settings shows them in: smallest to biggest, then the classic pill. */
export const AVATAR_ORDER = ["eyes", "head", "body", "pill"] as const satisfies readonly AvatarId[];
export const AVATAR_LABELS: Record<AvatarId, string> = { eyes: "Eyes only", head: "Head", body: "Full body", pill: "Classic pill" };
/** The full body's build (Avatar style: Full body); average unless chosen. */
export const BUILD_IDS = ["average", "slim", "sturdy"] as const;
export type BuildId = (typeof BUILD_IDS)[number];
export const BUILD_ORDER = ["slim", "average", "sturdy"] as const satisfies readonly BuildId[];
export const BUILD_LABELS: Record<BuildId, string> = { slim: "Slim", average: "Average", sturdy: "Sturdy" };
/** The full body's outfit: a tunic and red cape, a traveller's cloak, or bronze armour. */
export const OUTFIT_IDS = ["chiton", "traveller", "armour"] as const;
export type OutfitId = (typeof OUTFIT_IDS)[number];
export const OUTFIT_LABELS: Record<OutfitId, string> = { chiton: "Tunic and cape", traveller: "Traveller's cloak", armour: "Bronze armour" };
/** The head's height, px: any whole number in this range; `null` follows the bar's size. */
export const HEAD_SIZE = { min: 64, max: 240 } as const;
/** The head's height for each bar size, when `headSize` is `null`. */
export const HEAD_SIZE_AUTO = { small: 92, medium: 112, large: 134 } as const;
/** The head's own parts, each with its own switch (on by default). */
export const HEAD_PARTS = ["headHair", "headBeard", "headMustache", "headBrows", "headBlush"] as const;
export type HeadPart = (typeof HEAD_PARTS)[number];
export const HEAD_PART_LABELS: Record<HeadPart, string> = { headHair: "Curls", headBeard: "Beard", headMustache: "Mustache", headBrows: "Eyebrows", headBlush: "Rosy cheeks" };
/** The head's skin when the look has no skin tone of its own: a warm Mediterranean tan. */
export const HEAD_SKIN = "#D59A6C";
export const MOUTH_IDS = ["none", "line", "cartoon", "cat", "dot"] as const;
export type MouthId = (typeof MOUTH_IDS)[number];
export const NOSE_IDS = ["none", "button", "cat", "curve"] as const;
export type NoseId = (typeof NOSE_IDS)[number];
/** The mouth and nose are the exception to "off by default": the face has a mouth unless turned off. */
export const DEFAULT_MOUTH: MouthId = "line";
export const DEFAULT_NOSE: NoseId = "none";
export const LASH_LABELS: Record<LashId, string> = { none: "None", feminine: "Feminine", masculine: "Masculine" };
export const BROW_LABELS: Record<BrowId, string> = { none: "None", soft: "Soft", natural: "Natural", thick: "Thick", arched: "Arched" };
export const HAIR_LABELS: Record<HairId, string> = { none: "None", tuft: "Tuft", bangs: "Bangs", bun: "Bun", curly: "Curly", spiky: "Spiky", swept: "Swept", sidebangs: "Side bangs", bob: "Bob", long: "Long", waves: "Waves", ponytail: "Ponytail", pigtails: "Pigtails" };
export const MUSTACHE_LABELS: Record<MustacheId, string> = { none: "None", classic: "Classic", handlebar: "Handlebar", pencil: "Pencil", walrus: "Walrus" };
export const BEARD_LABELS: Record<BeardId, string> = { none: "None", stubble: "Stubble", goatee: "Goatee", chinstrap: "Chinstrap", full: "Full", curly: "Short curly" };
export const MOUTH_LABELS: Record<MouthId, string> = { none: "None", line: "Line", cartoon: "Cartoon", cat: "Cat", dot: "Dot" };
export const NOSE_LABELS: Record<NoseId, string> = { none: "None", button: "Button", cat: "Cat", curve: "Curve" };

const oneOf =
	<T extends string>(ids: readonly T[]) =>
	(id: string | undefined | null): T =>
		(ids as readonly string[]).includes(id ?? "") ? (id as T) : ids[0]!;
export const lashesOf = oneOf(LASH_IDS);
export const browsOf = oneOf(BROW_IDS);
export const hairOf = oneOf(HAIR_IDS);
export const mustacheOf = oneOf(MUSTACHE_IDS);
export const beardOf = oneOf(BEARD_IDS);
export const headwearOf = oneOf(HEADWEAR_IDS);
export const avatarOf = oneOf(AVATAR_IDS);
export const buildOf = oneOf(BUILD_IDS);
export const outfitOf = oneOf(OUTFIT_IDS);
/** A head height in px, or `null` (follow the bar's size) for anything that isn't a whole number in range. */
export const headSizeOf = (v: unknown): number | null => (typeof v === "number" && Number.isInteger(v) && v >= HEAD_SIZE.min && v <= HEAD_SIZE.max ? v : null);
/** A missing or unknown mouth or nose reads as the default (the mouth is on by default). */
export const mouthOf = (id: string | undefined | null): MouthId => ((MOUTH_IDS as readonly string[]).includes(id ?? "") ? (id as MouthId) : DEFAULT_MOUTH);
export const noseOf = (id: string | undefined | null): NoseId => ((NOSE_IDS as readonly string[]).includes(id ?? "") ? (id as NoseId) : DEFAULT_NOSE);

export const DEFAULT_HAIR_COLOUR = "#5B3B2C";

/** Hair colour swatches; any `#RRGGBB` is allowed through the picker. */
export const HAIR_COLOURS = [
	{ label: "Black", hex: "#1E1A1F" },
	{ label: "Dark brown", hex: "#3A2720" },
	{ label: "Brown", hex: "#5B3B2C" },
	{ label: "Auburn", hex: "#7E3224" },
	{ label: "Ginger", hex: "#C0622D" },
	{ label: "Blonde", hex: "#D8B46A" },
	{ label: "Grey", hex: "#9C9AA0" },
	{ label: "Plum", hex: "#524668" },
] as const;

/** Settings > Appearance: every part's style and colour. `null` colours: the mustache and beard
 * follow the hair, the lashes and brows take the automatic colour for the face (skin). */
export interface Appearance {
	/** The avatar style: the cute head, its eyes only, the full body, or the classic pill. */
	avatar: AvatarId;
	/** The full body's build and outfit. */
	bodyBuild: BuildId;
	bodyOutfit: OutfitId;
	/** The head's height in px, or `null` to follow the bar's size (`HEAD_SIZE_AUTO`). */
	headSize: number | null;
	/** The head's own parts (`HEAD_PARTS`), each on unless switched off. */
	headHair: boolean;
	headBeard: boolean;
	headMustache: boolean;
	headBrows: boolean;
	headBlush: boolean;
	/** Worn over the hair. */
	headwear: HeadwearId;
	hair: HairId;
	hairColour: string;
	mustache: MustacheId;
	mustacheColour: string | null;
	beard: BeardId;
	beardColour: string | null;
	lashes: LashId;
	lashColour: string | null;
	brows: BrowId;
	browColour: string | null;
	/** Drawn in the eye colour and changing with every look (mouth.ts). */
	mouth: MouthId;
	nose: NoseId;
	/** A skin tone `#RRGGBB` for the face inside the pill, or `null` for the theme's own face (today's look). */
	skin: string | null;
	/** Greek touches, each on by default and each with its own switch: the helmet's crest sways
	 * while Hermes works, the headwear glints once when a task finishes, and a Greek-key band runs
	 * under the Settings and History headers. */
	crestSway: boolean;
	finishGlint: boolean;
	greekKey: boolean;
}

/** The short dark curly beard of the Greek look. */
export const GREEK_BEARD_COLOUR = "#4A3324";

/** The Greek look: the helmet and a short dark curly beard (and the Aegean theme, `DEFAULT_THEME`).
 * "Use the Greek look" puts it on; new installs start on the plain classic pill. */
export const GREEK_LOOK = { avatar: "head", headwear: "helmet", beard: "curly", beardColour: GREEK_BEARD_COLOUR } as const satisfies Partial<Appearance>;

export function defaultAppearance(): Appearance {
	return { avatar: "pill", headwear: "none", beard: "none", beardColour: null, bodyBuild: "average", bodyOutfit: "chiton", headSize: null, headHair: true, headBeard: true, headMustache: true, headBrows: true, headBlush: true, hair: "none", hairColour: DEFAULT_HAIR_COLOUR, mustache: "none", mustacheColour: null, lashes: "none", lashColour: null, brows: "none", browColour: null, mouth: DEFAULT_MOUTH, nose: DEFAULT_NOSE, skin: null, crestSway: true, finishGlint: true, greekKey: true };
}

/** True when the face already wears the Greek look on the Aegean theme ("Use the Greek look" has nothing to do). */
export function isGreekLook(theme: string, a: Appearance): boolean {
	return theme === DEFAULT_THEME && a.avatar === GREEK_LOOK.avatar && a.headwear === GREEK_LOOK.headwear && a.beard === GREEK_LOOK.beard && a.beardColour === GREEK_LOOK.beardColour;
}

const partColour = (v: unknown): string | null => (isHexColour(v) ? v.toUpperCase() : null);

/**
 * The appearance as the UI uses it, from whatever the settings hold: unknown styles read as
 * "none", bad colours as the default.
 */
export function appearanceOf(raw: Partial<Record<keyof Appearance, unknown>> | undefined | null): Appearance {
	const a = raw ?? {};
	const str = (v: unknown) => (typeof v === "string" ? v : null);
	return {
		avatar: avatarOf(str(a.avatar)),
		bodyBuild: buildOf(str(a.bodyBuild)),
		bodyOutfit: outfitOf(str(a.bodyOutfit)),
		headSize: headSizeOf(a.headSize),
		headHair: a.headHair !== false,
		headBeard: a.headBeard !== false,
		headMustache: a.headMustache !== false,
		headBrows: a.headBrows !== false,
		headBlush: a.headBlush !== false,
		headwear: headwearOf(str(a.headwear)),
		hair: hairOf(str(a.hair)),
		hairColour: isHexColour(a.hairColour) ? a.hairColour.toUpperCase() : DEFAULT_HAIR_COLOUR,
		mustache: mustacheOf(str(a.mustache)),
		mustacheColour: partColour(a.mustacheColour),
		beard: beardOf(str(a.beard)),
		beardColour: partColour(a.beardColour),
		lashes: lashesOf(str(a.lashes)),
		lashColour: partColour(a.lashColour),
		brows: browsOf(str(a.brows)),
		browColour: partColour(a.browColour),
		mouth: mouthOf(str(a.mouth)),
		nose: noseOf(str(a.nose)),
		skin: partColour(a.skin),
		// Missing or not a boolean: on, as by default.
		crestSway: a.crestSway !== false,
		finishGlint: a.finishGlint !== false,
		greekKey: a.greekKey !== false,
	};
}

/** The colours each part is drawn in (never the theme's): the hair's own, the mustache and beard's own or
 * the hair's, and the lashes and brows' own or the automatic one (dark on a light face, a soft
 * light colour on a dark one). */
export function partColours(a: Appearance): { hair: string; mustache: string; beard: string; lashes: string; brows: string } {
	const auto = faceIsLight(a.skin) ? "#2B2433" : "#F3EEFC";
	return {
		hair: a.hairColour,
		mustache: a.mustacheColour ?? a.hairColour,
		beard: a.beardColour ?? a.hairColour,
		lashes: a.lashColour ?? auto,
		brows: a.browColour ?? auto,
	};
}

/** A gradient and accents made from one hair colour: lighter on top, darker below, a deeper
 * shade for the locks behind, and a sheen that reads on light and dark colours alike. */
export function hairInk(colour: string): { hi: string; lo: string; shade: string; edge: string; strand: string; shine: number } {
	const c = isHexColour(colour) ? colour : DEFAULT_HAIR_COLOUR;
	const light = luminance(c) > 0.35;
	return {
		hi: mix(c, "#FFFFFF", light ? 0.18 : 0.2),
		lo: mix(c, "#000000", light ? 0.22 : 0.35),
		shade: mix(c, "#000000", 0.5),
		edge: light ? "rgb(40 26 16 / 0.35)" : "rgb(255 255 255 / 0.18)",
		strand: `${mix(c, "#000000", light ? 0.42 : 0.55)}`,
		shine: light ? 0.4 : 0.28,
	};
}

/** `a` moved toward `b` by `t` (0–1), as `#RRGGBB`. */
export function mix(a: string, b: string, t: number): string {
	const x = rgb(a);
	const y = rgb(b);
	return toHex([0, 1, 2].map((i) => x[i]! + (y[i]! - x[i]!) * t) as [number, number, number]);
}

// ── eye colour ──

export const FIXED_COLOURS = {
	cyan: "#5EF6F0",
	lime: "#A8F54A",
	amber: "#FFC24A",
	pink: "#FF8AD0",
	violet: "#B79CFF",
	white: "#F4F7FA",
} as const;

export const EYE_COLOUR_LABELS: Record<EyeColourId, string> = {
	level: "By thinking level",
	cyan: "Cyan",
	lime: "Lime",
	amber: "Amber",
	pink: "Pink",
	violet: "Violet",
	white: "White",
	custom: "Custom",
};

export function eyeColourOf(id: string | undefined | null): EyeColourId {
	return (EYE_COLOUR_IDS as readonly string[]).includes(id ?? "") ? (id as EyeColourId) : "level";
}

/** The resting tint: by thinking level (today's behaviour), a fixed colour, or the custom one. State colours are not touched. */
export function restingTint(level: ThinkingLevel, choice?: string | null, custom?: string | null): string {
	const id = eyeColourOf(choice);
	if (id === "level") return TINTS[level] ?? (level === "none" ? TINTS.off : TINTS.medium);
	if (id === "custom") return customColourOf(custom);
	return FIXED_COLOURS[id];
}
