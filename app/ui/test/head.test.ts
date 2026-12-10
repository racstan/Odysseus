import { describe, expect, test } from "bun:test";
import { appearanceOf, defaultAppearance, DEFAULT_THEME, GREEK_LOOK, HEAD_SIZE, HEAD_SIZE_AUTO, headSizeOf, isGreekLook } from "../src/lib/appearance.ts";
import { beardPuffs, HEAD_VIEW, HELMET, headGeometry, headHeightFor, headRoom, laurelWreath, topCurls } from "../src/lib/eyes/headArt.ts";
import { DEFAULT_LAYOUT, SIZES, shapesFor, sideFor, stageSize, stripFor } from "../src/main/stage.ts";

describe("The human head", () => {
	test("has every part on and its size following the bar; the Greek look puts it on", () => {
		const a = defaultAppearance();
		expect(a.avatar).toBe("pill");
		expect(a.headSize).toBeNull();
		expect([a.headHair, a.headBeard, a.headMustache, a.headBrows, a.headBlush]).toEqual([true, true, true, true, true]);
		expect(isGreekLook(DEFAULT_THEME, { ...a, ...GREEK_LOOK })).toBe(true);
		expect(isGreekLook(DEFAULT_THEME, { ...a, ...GREEK_LOOK, avatar: "pill" })).toBe(false);
		expect(GREEK_LOOK.avatar).toBe("head");
	});

	test("reads its settings leniently, and each part switches off on its own", () => {
		expect(appearanceOf({}).avatar).toBe("pill");
		expect(appearanceOf({ avatar: "head" }).avatar).toBe("head");
		expect(appearanceOf({ avatar: "robot" }).avatar).toBe("pill");
		const off = appearanceOf({ headBeard: false, headHair: "no" });
		expect(off.headBeard).toBe(false);
		expect(off.headHair).toBe(true);
		expect(off.headMustache).toBe(true);
		for (const [v, want] of [
			[HEAD_SIZE.min, HEAD_SIZE.min],
			[HEAD_SIZE.max, HEAD_SIZE.max],
			[HEAD_SIZE.min - 1, null],
			[HEAD_SIZE.max + 1, null],
			[100.5, null],
			["120", null],
		] as const)
			expect(headSizeOf(v)).toBe(want);
		expect(headHeightFor(null, "medium", HEAD_SIZE_AUTO)).toBe(HEAD_SIZE_AUTO.medium);
		expect(headHeightFor(200, "medium", HEAD_SIZE_AUTO)).toBe(200);
	});

	test("keeps human proportions at any size", () => {
		const base = headGeometry(HEAD_VIEW.h);
		for (let h = HEAD_SIZE.min; h <= HEAD_SIZE.max; h += 8) {
			const g = headGeometry(h);
			const k = h / HEAD_VIEW.h;
			expect(g.width).toBeCloseTo(HEAD_VIEW.w * k, -0.5);
			expect(g.eyeSize / g.height).toBeCloseTo(base.eyeSize / base.height, 2);
			expect(g.spacing / g.width).toBeCloseTo(base.spacing / base.width, 1);
			// The eyes are a modest part of the face: each under a sixth of the head's width.
			expect(g.eyeSize).toBeLessThan(g.width / 6);
			// The mouth sits below the eyes, inside the head.
			expect(g.mouth.y).toBeGreaterThan(g.eyes.y + g.eyeSize);
			expect(g.mouth.y).toBeLessThan(g.height);
		}
	});

	test("the window keeps room for the whole head, rising away from the bubble", () => {
		for (const d of Object.values(SIZES)) {
			for (const h of [HEAD_SIZE.min, 92, 134, HEAD_SIZE.max]) {
				const g = headGeometry(h);
				for (const above of [false, true]) {
					const room = headRoom(h, d.pillW, d.pillH, above);
					// Nothing clipped: the head fits the pill plus the room round it.
					expect(d.pillW + room.left + room.right).toBeGreaterThanOrEqual(g.width);
					expect(room.above + room.down).toBeGreaterThanOrEqual(g.height);
					// Below the bar the bubble has its room; the head grows the other way.
					if (above) expect(room.above).toBe(0);
					else expect(room.down).toBe(d.pillH);
					const layout = { ...DEFAULT_LAYOUT, above };
					const strip = stripFor(layout, room, d.pillH);
					const stage = stageSize(d, strip, sideFor(room));
					const shapes = shapesFor(d, layout, { headW: d.pillW, headH: d.pillH, bubbleH: 0, hair: room, hairRoom: room });
					const clip = shapes[1]!;
					expect(clip.h).toBeGreaterThanOrEqual(g.height);
					expect(clip.w).toBeGreaterThanOrEqual(g.width);
					expect(clip.y).toBeGreaterThanOrEqual(0);
					expect(clip.y + clip.h).toBeLessThanOrEqual(stage.h);
					expect(clip.x).toBeGreaterThanOrEqual(0);
					expect(clip.x + clip.w).toBeLessThanOrEqual(stage.w);
				}
			}
		}
	});

	test("its artwork stays inside the head's box", () => {
		const inside = (x: number, y: number) => x >= HEAD_VIEW.x && x <= HEAD_VIEW.x + HEAD_VIEW.w && y >= HEAD_VIEW.y && y <= HEAD_VIEW.y + HEAD_VIEW.h;
		// With their outline (HumanHead draws it 1.1 units past each puff).
		for (const p of [...beardPuffs().puffs, ...topCurls(), ...HELMET.crest]) {
			const r = p.r + 1.1;
			expect(inside(p.x - r, p.y - r) && inside(p.x + r, p.y + r), `${p.x},${p.y}`).toBe(true);
		}
		for (const d of laurelWreath().leaves) expect(d).not.toContain("NaN");
	});
});
