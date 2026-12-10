// The cute human head (Settings > Appearance > Avatar: Head). Drawn in `HEAD_VIEW` units, 120
// wide; the eyes, brows and mouth are the eye engine's own (Eyes.svelte in its human mode,
// Mouth.svelte), placed over the face, so the head blinks, looks around and shows every look.
// Hair, the beard and the crest are soft clouds: overlapping circles with one outline round them.

import type { HeadwearId } from "../appearance.ts";

export const HEAD_VIEW = { x: 0, y: -10, w: 120, h: 136 } as const;

/** The outline and the hair's colours. */
export const HEAD_INK = { line: "#4A2A18", hair: "#3A2618", curl: "#5A3F2A" } as const;

export interface Puff {
	x: number;
	y: number;
	r: number;
}

/** Where things sit on a head `height` px tall: its size, the eyes and the mouth, in px from the
 * head's top-left corner. The eyes are 18 units across, 32 apart, centred at y 80. */
export function headGeometry(height: number) {
	const s = height / HEAD_VIEW.h;
	const eyeSize = 18 * s;
	const spacing = 32 * s;
	const box = (eyeSize * 108) / 68;
	const px = (x: number, y: number) => ({ x: (x - HEAD_VIEW.x) * s, y: (y - HEAD_VIEW.y) * s });
	const eyeL = px(44, 80);
	return {
		scale: s,
		width: Math.round(HEAD_VIEW.w * s),
		height: Math.round(height),
		eyeSize,
		spacing,
		/** The Eyes box's top-left corner, so its first eye is centred on the left eye. */
		eyes: { x: eyeL.x - box / 2, y: eyeL.y - box / 2 },
		/** The middle of the mouth. */
		mouth: px(60, 101.5),
		/** The mouth's size for Mouth.svelte, which sizes it from an eye size: 14 units wide. */
		mouthEye: (24 * s) / (40 * 0.042),
	};
}

/** Room a head `height` px tall needs round a pill `pillW` × `pillH`, as hair room (stage.ts
 * `HairRoom`): centred on the pill, its bottom on the pill's bottom, or its top on the pill's top
 * when the bar grows upward (`above`), so it rises away from the bubble. */
export function headRoom(height: number, pillW: number, pillH: number, above: boolean): { left: number; right: number; above: number; down: number } {
	const g = headGeometry(height);
	const side = Math.max(0, Math.ceil((g.width - pillW) / 2));
	const h = Math.ceil(g.height);
	return above ? { left: side, right: side, above: 0, down: Math.max(h, pillH) } : { left: side, right: side, above: Math.max(0, h - pillH), down: pillH };
}

/** The head's height when it follows the bar's size. */
export function headHeightFor(size: number | null, barSize: "small" | "medium" | "large" | undefined, auto: Record<"small" | "medium" | "large", number>): number {
	return size ?? auto[barSize ?? "small"] ?? auto.small;
}

const r1 = (n: number) => Math.round(n * 10) / 10;

export const FACE = "M 60 40 C 85 40 99 56 99 77 C 99 99 82 113 60 113 C 38 113 21 99 21 77 C 21 56 35 40 60 40 Z";
export const EARS: Puff[] = [
	{ x: 20, y: 82, r: 7 },
	{ x: 100, y: 82, r: 7 },
];
export const EAR_FOLDS = ["M 21.5 78.5 Q 18 82 21.2 85.5", "M 98.5 78.5 Q 102 82 98.8 85.5"];
export const NOSE = "M 57.6 90.4 Q 60 93 62.4 90.4";
export const BLUSH: Puff[] = [
	{ x: 32.5, y: 93, r: 7 },
	{ x: 87.5, y: 93, r: 7 },
];
export const MUSTACHE = "M 60 96 C 56 93 50.5 93 48.5 96.5 C 51.5 99 56.5 99 60 97.6 C 63.5 99 68.5 99 71.5 96.5 C 69.5 93 64 93 60 96 Z";

/** A soft curl mark inside a puff. */
export function curlMark({ x, y, r }: Puff): string {
	const s = r * 0.42;
	return `M ${r1(x - s)} ${r1(y + s * 0.3)} Q ${r1(x - s)} ${r1(y - s)} ${r1(x + 0.2)} ${r1(y - s)} Q ${r1(x + s)} ${r1(y - s)} ${r1(x + s)} ${r1(y + 0.2)}`;
}

/** The short fluffy beard round the jaw, and the curl marks in its lower puffs. */
export function beardPuffs(): { puffs: Puff[]; curls: Puff[] } {
	const puffs: Puff[] = [];
	for (let i = 0; i < 11; i++) {
		const a = ((158 - i * 13.6) * Math.PI) / 180;
		puffs.push({ x: r1(60 + 33 * Math.cos(a) * 1.02), y: r1(86 + 27 * Math.sin(a)), r: i > 2 && i < 8 ? 7.2 : 6.2 });
	}
	puffs.push({ x: 51, y: 112, r: 6.5 }, { x: 69, y: 112, r: 6.5 }, { x: 60, y: 115, r: 7 });
	return { puffs, curls: puffs.filter((p, i) => i % 2 === 0 && p.y > 96) };
}
/** The skin under the smile, so the mouth sits on the face inside the beard. */
export const CHIN = { x: 60, y: 103.5, rx: 9.5, ry: 5.6 };

/** Curls under a hat: at the temples, below its rim. */
export function sideCurls(): Puff[] {
	const t = 68;
	return [
		{ x: 22, y: t - 4, r: 5.6 },
		{ x: 98, y: t - 4, r: 5.6 },
		{ x: 19, y: t + 2, r: 6.2 },
		{ x: 16.5, y: t + 10, r: 6 },
		{ x: 101, y: t + 2, r: 6.2 },
		{ x: 103.5, y: t + 10, r: 6 },
	];
}

/** A fluffy cloud of curls over the whole head, for no hat or the laurel. */
export function topCurls(): Puff[] {
	const puffs: Puff[] = [];
	for (let a = 190; a <= 350; a += 20) {
		const t = (a * Math.PI) / 180;
		puffs.push({ x: r1(60 + 41 * Math.cos(t)), y: r1(70 + 36 * Math.sin(t)), r: 9 });
	}
	puffs.push({ x: 60, y: 36, r: 10 }, { x: 44, y: 40, r: 9 }, { x: 76, y: 40, r: 9 }, { x: 17, y: 80, r: 6.4 }, { x: 103, y: 80, r: 6.4 });
	return puffs;
}
export const FRINGE: Puff[] = [
	{ x: 36, y: 50, r: 6.2 },
	{ x: 47, y: 46, r: 6.4 },
	{ x: 60, y: 45, r: 6.6 },
	{ x: 73, y: 46, r: 6.4 },
	{ x: 84, y: 50, r: 6.2 },
];

/** The hair for a head wearing `headwear`: curls at the temples under a hat, a whole cloud otherwise. */
export function hairFor(headwear: HeadwearId): { back: Puff[]; front: Puff[] } {
	return headwear === "helmet" || headwear === "pilos" ? { back: sideCurls(), front: [] } : { back: topCurls(), front: FRINGE };
}

// ── headwear ──

/** The toy-like Corinthian helmet, a bit big for him and tipped back: its lower edge (cheek
 * guards, an arch over each eye and the nose guard) rests on the forehead. */
export const HELMET = {
	shell: "M 12.5 66 C 8 30 31 10 60 10 C 89 10 112 30 107.5 66 C 107.5 74 95 76 92.5 69 C 90 61.5 84 57.5 76.5 57.5 C 70.5 57.5 66.5 59.5 64.6 62.4 C 64 67.4 56 67.4 55.4 62.4 C 53.5 59.5 49.5 57.5 43.5 57.5 C 36 57.5 30 61.5 27.5 69 C 25 76 12.5 74 12.5 66 Z",
	groove: "M 18 64 C 16.5 54 22 49 30 48.2 C 40 47.4 50 50 57 55.5 M 102 64 C 103.5 54 98 49 90 48.2 C 80 47.4 70 50 63 55.5",
	shine: "M 27 38 C 33 25 45 17.5 58 16.5",
	holder: "M 54 9 Q 60 6.5 66 9 L 66 13 Q 60 11.5 54 13 Z",
	rivets: [
		{ x: 21, y: 61, r: 1.5 },
		{ x: 99, y: 61, r: 1.5 },
	] as Puff[],
	crest: [
		{ x: 60, y: -4.5, r: 7.2 },
		{ x: 51.5, y: 0.5, r: 6.2 },
		{ x: 68.5, y: 0.5, r: 6.2 },
		{ x: 55, y: 6, r: 5.8 },
		{ x: 65, y: 6, r: 5.8 },
	] as Puff[],
};

/** The felt traveller's cap: a soft cone and its band. */
export const PILOS = {
	cone: "M 20 62 C 22 36 42 -2 57 -7.5 C 59 -8.3 61 -8.3 63 -7.5 C 78 -2 98 36 100 62 Z",
	shine: "M 38 40 C 42 25 49 10 56 0",
	band: "M 13 64 C 30 51 90 51 107 64 C 108.5 70.5 104 74 99 72.5 C 80 64 40 64 21 72.5 C 16 74 11.5 70.5 13 64 Z",
	seam: "M 19 65.5 C 35 57 85 57 101 65.5",
};

/** The gold laurel wreath: two branches from behind the ears meeting over the forehead. */
export function laurelWreath(): { stems: string[]; leaves: string[]; berry: Puff } {
	const p = [
		[21, 68],
		[22, 52],
		[38, 41],
		[56, 39.5],
	] as const;
	const leaves: string[] = [];
	for (let i = 0; i < 6; i++) {
		const t = i / 5.6;
		const u = 1 - t;
		const at = (k: 0 | 1) => u ** 3 * p[0][k] + 3 * u ** 2 * t * p[1][k] + 3 * u * t ** 2 * p[2][k] + t ** 3 * p[3][k];
		const tan = (k: 0 | 1) => 3 * u ** 2 * (p[1][k] - p[0][k]) + 6 * u * t * (p[2][k] - p[1][k]) + 3 * t ** 2 * (p[3][k] - p[2][k]);
		const bx = at(0);
		const by = at(1);
		const ang = Math.atan2(tan(1), tan(0));
		for (const side of [-1, 1]) {
			const a = ang + (side * 40 * Math.PI) / 180;
			const ex = bx + 9.5 * Math.cos(a);
			const ey = by + 9.5 * Math.sin(a);
			const nx = -Math.sin(a);
			const ny = Math.cos(a);
			const mx = (bx + ex) / 2;
			const my = (by + ey) / 2;
			const w = 3.6;
			leaves.push(`M ${r1(bx)} ${r1(by)} Q ${r1(mx + nx * w)} ${r1(my + ny * w)} ${r1(ex)} ${r1(ey)} Q ${r1(mx - nx * w)} ${r1(my - ny * w)} ${r1(bx)} ${r1(by)} Z`);
		}
	}
	const stem = `M ${p[0][0]} ${p[0][1]} C ${p[1][0]} ${p[1][1]} ${p[2][0]} ${p[2][1]} ${p[3][0]} ${p[3][1]}`;
	return { stems: [stem], leaves, berry: { x: 60, y: 39.5, r: 3 } };
}
