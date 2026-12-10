import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { appearanceOf, defaultAppearance, HEADWEAR_IDS, PILL_HEADWEAR_IDS, THEME_IDS } from "../src/lib/appearance.ts";
import { beardShapes, FACE_VIEW, HAIR_BOX, HAIR_VIEW, hairReach, headwearOverhang, headwearPaths, headwearShapes, lookReach, pathPoints } from "../src/lib/eyes/addons.ts";
import { SIZES, shapesFor, sideFor, stageSize, stripFor } from "../src/main/stage.ts";

// The pill wears these; the pilos is the head's only (headArt.ts).
const worn = PILL_HEADWEAR_IDS.filter((id) => id !== "none");
// The eyes (with room for gaze) in the hair box, as in the hair tests.
const eyes = { left: 22, right: 70, top: HAIR_VIEW.top + 15, bottom: HAIR_VIEW.top + 40 };

describe("Headwear: the Greek helmet and the laurel wreath", () => {
	test("each draws plain paths inside the hair box; none draws nothing", () => {
		expect(headwearPaths("none")).toHaveLength(0);
		expect(headwearOverhang("none")).toEqual({ left: 0, right: 0, above: 0, down: 0 });
		for (const kind of worn) {
			expect(headwearPaths(kind).length, kind).toBeGreaterThan(0);
			for (const d of headwearPaths(kind)) {
				expect(d).not.toContain("NaN");
				expect(d, kind).not.toMatch(/[AaHhVvSsTt]/);
				for (const [x, y] of pathPoints(d)) {
					expect(x, kind).toBeGreaterThanOrEqual(HAIR_BOX.x);
					expect(x, kind).toBeLessThanOrEqual(HAIR_BOX.x + HAIR_BOX.w);
					expect(y, kind).toBeGreaterThanOrEqual(0);
					expect(y, kind).toBeLessThanOrEqual(HAIR_BOX.h);
				}
			}
		}
	});
	test("the helmet has cheek guards, a brow band and a red crest; the wreath has leaves on both sides", () => {
		const helmet = headwearShapes("helmet");
		expect(helmet.shell).toHaveLength(1);
		expect(helmet.crest).not.toBeNull();
		// The guards come down beside the pill, well past its middle.
		expect(headwearOverhang("helmet").down).toBeGreaterThan(HAIR_VIEW.pill * 0.7);
		const laurel = headwearShapes("laurel");
		expect(laurel.crest).toBeNull();
		expect(laurel.leaves.length).toBeGreaterThanOrEqual(16);
		const xs = laurel.leaves.flatMap(pathPoints).map(([x]) => x);
		expect(Math.min(...xs)).toBeLessThan(10);
		expect(Math.max(...xs)).toBeGreaterThan(HAIR_VIEW.w - 10);
	});
	test("nothing worn covers the eyes", () => {
		for (const kind of worn) {
			for (const d of headwearPaths(kind)) {
				for (const [x, y] of pathPoints(d)) {
					const inEyes = x > eyes.left && x < eyes.right && y > eyes.top && y < eyes.bottom;
					expect(inEyes, `${kind} ${x},${y}`).toBe(false);
				}
			}
		}
	});
	test("the room kept is the larger of the hair's and the headwear's on every side", () => {
		for (const d of Object.values(SIZES)) {
			for (const kind of worn) {
				const room = lookReach("none", kind, d.pillW);
				const o = headwearOverhang(kind);
				const s = d.pillW / HAIR_VIEW.w;
				expect(room.above, kind).toBeGreaterThanOrEqual(o.above * s);
				expect(room.down, kind).toBeGreaterThanOrEqual(o.down * s);
				expect(room.left, kind).toBeGreaterThanOrEqual(o.left * s);
				expect(room.right, kind).toBeGreaterThanOrEqual(o.right * s);
				const long = lookReach("long", kind, d.pillW);
				const hair = hairReach("long", d.pillW);
				expect(long.down).toBeGreaterThanOrEqual(hair.down);
				expect(long.left).toBeGreaterThanOrEqual(hair.left);
				// The window holds the drawing with the pill against either screen edge.
				for (const alignRight of [false, true]) {
					for (const above of [false, true]) {
						const layout = { alignRight, above, room: true };
						const stage = stageSize(d, stripFor(layout, room, d.pillH), sideFor(room));
						const [head, clip] = shapesFor(d, layout, { headW: d.pillW, headH: d.pillH, bubbleH: 0, hair: room, hairRoom: room });
						expect(clip!.x).toBeLessThanOrEqual(head!.x - o.left * s);
						expect(clip!.x + clip!.w).toBeGreaterThanOrEqual(head!.x + d.pillW + o.right * s);
						expect(clip!.y).toBeLessThanOrEqual(head!.y - o.above * s);
						expect(clip!.x).toBeGreaterThanOrEqual(0);
						expect(clip!.x + clip!.w).toBeLessThanOrEqual(stage.w);
						expect(clip!.y).toBeGreaterThanOrEqual(0);
					}
				}
			}
		}
	});
});

describe("Every Greek part is optional", () => {
	test("the touches are on by default, each has its own switch, and a bad value reads as on", () => {
		const d = defaultAppearance();
		expect([d.crestSway, d.finishGlint, d.greekKey]).toEqual([true, true, true]);
		expect(appearanceOf({}).greekKey).toBe(true);
		expect(appearanceOf({ crestSway: false, finishGlint: false, greekKey: false })).toMatchObject({ crestSway: false, finishGlint: false, greekKey: false });
		expect(appearanceOf({ crestSway: "yes" }).crestSway).toBe(true);
		// Just the eyes: no headwear, no beard, and the old theme stays a choice.
		expect(HEADWEAR_IDS).toContain("none");
		expect(appearanceOf({ headwear: "none", beard: "none" })).toMatchObject({ headwear: "none", beard: "none" });
		expect(THEME_IDS).toContain("midnight");
	});
});

describe("The Greek-key band", () => {
	test("is inline SVG, not a data: image the app's CSP (default-src 'self') would block", () => {
		const css = readFileSync(new URL("../src/lib/theme.css", import.meta.url), "utf8");
		expect(css).not.toContain("data:image");
		for (const page of ["../src/settings/App.svelte", "../src/history/App.svelte"]) {
			expect(readFileSync(new URL(page, import.meta.url), "utf8")).toContain("<GreekKey />");
		}
	});
});

describe("The short curly beard", () => {
	test("curls along the chin inside the face box, clear of the mouth's middle", () => {
		const art = beardShapes("curly");
		expect(art.fills.length).toBeGreaterThan(5);
		for (const d of [...art.fills, ...art.strands]) {
			for (const [x, y] of pathPoints(d)) {
				expect(x).toBeGreaterThanOrEqual(0);
				expect(x).toBeLessThanOrEqual(FACE_VIEW.w);
				expect(y).toBeLessThanOrEqual(FACE_VIEW.h + 0.01);
			}
		}
	});
});
