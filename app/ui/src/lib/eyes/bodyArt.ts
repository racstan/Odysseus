// The cute full-body figure (Settings > Appearance > Avatar style: Full body). The head is the
// human head (HumanHead.svelte, headArt.ts) drawn at the top; the body is drawn here in the same
// units, so the two line up: the head's box is x 0–120, y -10–126 of the body's view. A short,
// soft chibi body about three faces tall: a rounded tunic, stubby arms and legs, mitten hands.
// Arms and legs are thick stroked lines with the outline stroked under them.

import type { BuildId } from "../appearance.ts";
import { headGeometry, HEAD_VIEW } from "./headArt.ts";
import type { EyeState } from "./look.ts";

export const BODY_VIEW = { x: -40, y: -10, w: 200, h: 262 } as const;


export const POSE_IDS = ["rest", "thinking", "talking", "waving"] as const;
export type PoseId = (typeof POSE_IDS)[number];

export interface Pt {
	x: number;
	y: number;
}

/** Shoulder, waist and hem half-widths, and how far the tummy rounds out. */
const BUILDS: Record<BuildId, { shoulder: number; waist: number; hem: number; belly: number; arm: number; leg: number }> = {
	slim: { shoulder: 21, waist: 15, hem: 22, belly: 0, arm: 9.5, leg: 10.5 },
	average: { shoulder: 27, waist: 24, hem: 30, belly: 3, arm: 11.5, leg: 13 },
	sturdy: { shoulder: 34, waist: 36, hem: 39, belly: 9, arm: 14, leg: 15.5 },
};

/** The levels down the body, in body units. */
export const Y = { neck: 104, shoulder: 123, armpit: 131, waist: 170, hem: 204, ankle: 238, sole: 246 } as const;

/** Where a figure `height` px tall puts things: its width, the head's geometry and corner. */
export function bodyGeometry(height: number) {
	const s = height / BODY_VIEW.h;
	const head = headGeometry(HEAD_VIEW.h * s);
	return {
		scale: s,
		width: Math.round(BODY_VIEW.w * s),
		height: Math.round(height),
		head,
		/** The head's top-left corner in the figure, px. */
		headAt: { x: (HEAD_VIEW.x - BODY_VIEW.x) * s, y: (HEAD_VIEW.y - BODY_VIEW.y) * s },
	};
}

const r1 = (n: number) => Math.round(n * 10) / 10;
const p = (x: number, y: number): Pt => ({ x: r1(x), y: r1(y) });

export interface Arm {
	shoulder: Pt;
	elbow: Pt;
	hand: Pt;
	/** 0: behind the tunic, 1: over the tunic, 2: over the head too (a hand at the chin, a wave). */
	layer: 0 | 1 | 2;
	/** The hand's turn, degrees: 0 is a resting hand, the thumb toward the body. */
	turn: number;
	open: boolean;
}

export interface Body {
	build: (typeof BUILDS)[BuildId];
	torso: string;
	belt: string;
	hemLine: string;
	cape: string;
	cloak: string;
	cuirass: string;
	plates: string[];
	strips: string[];
	legs: { hip: Pt; ankle: Pt; foot: Pt }[];
	arms: [Arm, Arm];
	neck: { x: number; y: number; w: number; h: number };
}

/** The body for a build and a pose. Arms are [viewer's left, viewer's right]. */
export function bodyFor(buildId: BuildId, pose: PoseId): Body {
	const b = BUILDS[buildId];
	const c = 60;
	const sh = b.shoulder;
	const wa = b.waist;
	const he = b.hem;
	const bel = b.belly;
	const top = Y.shoulder;
	const torso = [
		`M ${c - sh} ${top + 12}`,
		`Q ${c - sh} ${top} ${c - sh + 12} ${top}`,
		`L ${c + sh - 12} ${top}`,
		`Q ${c + sh} ${top} ${c + sh} ${top + 12}`,
		`C ${c + sh + bel} ${top + 28} ${c + wa + bel} ${Y.waist - 14} ${c + wa} ${Y.waist}`,
		`L ${c + he} ${Y.hem - 2}`,
		`Q ${c} ${Y.hem + 6} ${c - he} ${Y.hem - 2}`,
		`L ${c - wa} ${Y.waist}`,
		`C ${c - wa - bel} ${Y.waist - 14} ${c - sh - bel} ${top + 28} ${c - sh} ${top + 12}`,
		"Z",
	].join(" ");
	const belt = `M ${c - wa - 0.5} ${Y.waist - 1} Q ${c} ${Y.waist + 4} ${c + wa + 0.5} ${Y.waist - 1}`;
	const hemLine = `M ${c - he + 1.5} ${Y.hem - 6} Q ${c} ${Y.hem + 1.5} ${c + he - 1.5} ${Y.hem - 6}`;
	const cape = `M ${c - sh + 6} ${top - 1} C ${c - sh - 10} ${top + 40} ${c - he - 16} ${Y.hem} ${c - he - 12} ${Y.hem + 18} Q ${c} ${Y.hem + 30} ${c + he + 12} ${Y.hem + 18} C ${c + he + 16} ${Y.hem} ${c + sh + 10} ${top + 40} ${c + sh - 6} ${top - 1} Z`;
	// A short traveller's cloak over the shoulders, rounded at the front.
	const cloak = `M ${c - sh - 3} ${top + 14} Q ${c - sh - 2} ${top - 3} ${c - 10} ${top - 3} L ${c + 10} ${top - 3} Q ${c + sh + 2} ${top - 3} ${c + sh + 3} ${top + 14} Q ${c + sh + 4} ${top + 34} ${c + 4} ${top + 40} L ${c} ${top + 30} L ${c - 4} ${top + 40} Q ${c - sh - 4} ${top + 34} ${c - sh - 3} ${top + 14} Z`;
	const cuirass = `M ${c - sh} ${top + 12} Q ${c - sh} ${top} ${c - sh + 12} ${top} L ${c + sh - 12} ${top} Q ${c + sh} ${top} ${c + sh} ${top + 12} C ${c + sh + bel} ${top + 28} ${c + wa + bel + 1} ${Y.waist - 14} ${c + wa + 1} ${Y.waist + 2} Q ${c} ${Y.waist + 8} ${c - wa - 1} ${Y.waist + 2} C ${c - wa - bel - 1} ${Y.waist - 14} ${c - sh - bel} ${top + 28} ${c - sh} ${top + 12} Z`;
	const plates = [
		`M ${c - sh * 0.62} ${top + 17} Q ${c - sh * 0.3} ${top + 24} ${c - 2} ${top + 17}`,
		`M ${c + 2} ${top + 17} Q ${c + sh * 0.3} ${top + 24} ${c + sh * 0.62} ${top + 17}`,
		`M ${c} ${top + 22} L ${c} ${Y.waist - 6}`,
	];
	const strips: string[] = [];
	const n = buildId === "sturdy" ? 7 : buildId === "slim" ? 5 : 6;
	for (let i = 0; i < n; i++) {
		const t = (i + 0.5) / n;
		const x0 = c - wa + 2 * wa * t;
		const x1 = c - he + 2 * he * t;
		const w0 = wa / n - 0.8;
		const w1 = he / n - 0.8;
		strips.push(`M ${r1(x0 - w0)} ${Y.waist + 2} L ${r1(x0 + w0)} ${Y.waist + 2} L ${r1(x1 + w1)} ${Y.hem - 2} Q ${r1(x1)} ${Y.hem + 1} ${r1(x1 - w1)} ${Y.hem - 2} Z`);
	}
	const legGap = Math.max(8, wa * 0.42);
	const legs = [-1, 1].map((side) => ({
		hip: p(c + side * legGap, Y.hem - 8),
		ankle: p(c + side * (legGap + 1.5), Y.ankle),
		foot: p(c + side * (legGap + 4), Y.sole - 3.5),
	}));
	const sL = p(c - sh + 5, Y.armpit);
	const sR = p(c + sh - 5, Y.armpit);
	const rest = (s: Pt, side: number): Arm => ({ shoulder: s, elbow: p(s.x + side * 9, 155), hand: p(s.x + side * 9, 177), layer: 0, turn: 0, open: false });
	let arms: [Arm, Arm];
	switch (pose) {
		case "thinking":
			arms = [
				{ shoulder: sL, elbow: p(sL.x - 1, 162), hand: p(sR.x - 3, 165), layer: 1, turn: -90, open: false },
				{ shoulder: sR, elbow: p(sR.x + 6, 161), hand: p(c + 13, 115), layer: 2, turn: 160, open: false },
			];
			break;
		case "talking":
			arms = [
				{ shoulder: sL, elbow: p(sL.x - 13, 157), hand: p(sL.x - 25, 139), layer: 1, turn: 40, open: true },
				{ shoulder: sR, elbow: p(sR.x + 13, 157), hand: p(sR.x + 25, 139), layer: 1, turn: -40, open: true },
			];
			break;
		case "waving":
			arms = [rest(sL, -1), { shoulder: sR, elbow: p(sR.x + 20, 124), hand: p(sR.x + 30, 94), layer: 2, turn: -170, open: true }];
			break;
		default:
			arms = [rest(sL, -1), rest(sR, 1)];
	}
	return {
		build: b,
		torso,
		belt,
		hemLine,
		cape,
		cloak,
		cuirass,
		plates,
		strips,
		legs,
		arms,
		neck: { x: c - 8, y: Y.neck, w: 16, h: Y.shoulder - Y.neck + 4 },
	};
}

/** A limb's centre line: shoulder, elbow, hand, the elbow softly rounded. */
export function limbPath(a: Pt, b: Pt, c: Pt): string {
	const k = 0.35;
	const i = { x: r1(b.x + (a.x - b.x) * k), y: r1(b.y + (a.y - b.y) * k) };
	const o = { x: r1(b.x + (c.x - b.x) * k), y: r1(b.y + (c.y - b.y) * k) };
	return `M ${a.x} ${a.y} L ${i.x} ${i.y} Q ${b.x} ${b.y} ${o.x} ${o.y} L ${c.x} ${c.y}`;
}

/** The point `t` of the way along a limb's first half, where a short sleeve ends. */
export function along(a: Pt, b: Pt, t: number): Pt {
	return p(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
}

/** Just the eyes (Avatar style: Eyes only) for a head `size` px tall: bigger than the head's own,
 * since they are all there is. The box holds both eyes and their brows. */
export function eyesGeometry(size: number) {
	const eyeSize = size * 0.32;
	const spacing = eyeSize * 1.9;
	const box = (eyeSize * 108) / 68;
	const padX = eyeSize * 0.25;
	const padTop = eyeSize * 0.45;
	return {
		width: Math.round(spacing + box + 2 * padX),
		height: Math.round(box + padTop + eyeSize * 0.15),
		eyeSize,
		spacing,
		eyes: { x: padX, y: padTop },
	};
}

/** The avatar styles drawn as a figure over the pill's corner (all but the classic pill). */
export type FigureKind = "head" | "eyes" | "body";

/** A figure's box and where its eyes go, for a head `size` px tall: the head itself, the eyes
 * alone, or the full body (whose head is that size). */
export function figureFor(kind: FigureKind, size: number) {
	if (kind === "eyes") return { kind, ...eyesGeometry(size), head: null, body: null };
	if (kind === "body") {
		const body = bodyGeometry((size * BODY_VIEW.h) / HEAD_VIEW.h);
		return { kind, width: body.width, height: body.height, eyeSize: body.head.eyeSize, spacing: body.head.spacing, eyes: { x: body.headAt.x + body.head.eyes.x, y: body.headAt.y + body.head.eyes.y }, head: body.head, body };
	}
	const head = headGeometry(size);
	return { kind, width: head.width, height: head.height, eyeSize: head.eyeSize, spacing: head.spacing, eyes: head.eyes, head, body: null };
}
export type Figure = ReturnType<typeof figureFor>;

/** Room a figure `width` × `height` px needs round a pill `pillW` × `pillH`, as hair room
 * (stage.ts `HairRoom`): centred on the pill, its bottom on the pill's bottom, or its top on the
 * pill's top when the bar grows upward (`above`), so it rises away from the bubble. */
export function figureRoom(width: number, height: number, pillW: number, pillH: number, above: boolean): { left: number; right: number; above: number; down: number } {
	const side = Math.max(0, Math.ceil((width - pillW) / 2));
	const h = Math.ceil(height);
	return above ? { left: side, right: side, above: 0, down: Math.max(h, pillH) } : { left: side, right: side, above: Math.max(0, h - pillH), down: pillH };
}

const THINKING: readonly EyeState[] = ["thinking", "pondering", "operating", "drawing", "curious", "confused"];
const HAPPY: readonly EyeState[] = ["happy", "laughing", "excited", "proud", "grateful", "hearts", "amazed", "relieved"];

/** The full body's pose for a look: thinking (and working) → a hand on the chin, replying and
 * the happy looks → open arms, a greeting → a wave, anything else → at rest. */
export function poseFor(state: EyeState, greeting: boolean): PoseId {
	if (greeting) return "waving";
	if (THINKING.includes(state)) return "thinking";
	if (state === "speaking" || HAPPY.includes(state)) return "talking";
	return "rest";
}
