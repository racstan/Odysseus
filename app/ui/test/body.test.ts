import { describe, expect, test } from "bun:test";
import { appearanceOf, AVATAR_ORDER, BUILD_IDS, defaultAppearance, HEAD_SIZE, OUTFIT_IDS } from "../src/lib/appearance.ts";
import { BODY_VIEW, bodyFor, figureFor, figureRoom, POSE_IDS, poseFor } from "../src/lib/eyes/bodyArt.ts";
import { HEAD_VIEW, headGeometry, headRoom } from "../src/lib/eyes/headArt.ts";
import { DEFAULT_LAYOUT, SIZES, shapesFor, sideFor, stageSize, stripFor } from "../src/main/stage.ts";

describe("The avatar styles", () => {
	test("offer eyes only, the head, the full body and the classic pill; the head stays the default", () => {
		expect(AVATAR_ORDER).toEqual(["eyes", "head", "body", "pill"]);
		const a = defaultAppearance();
		expect(a.avatar).toBe("head");
		expect([a.bodyBuild, a.bodyOutfit]).toEqual(["average", "chiton"]);
		for (const avatar of AVATAR_ORDER) expect(appearanceOf({ avatar }).avatar).toBe(avatar);
	});

	test("read the build and outfit leniently", () => {
		for (const b of BUILD_IDS) expect(appearanceOf({ bodyBuild: b }).bodyBuild).toBe(b);
		for (const o of OUTFIT_IDS) expect(appearanceOf({ bodyOutfit: o }).bodyOutfit).toBe(o);
		expect(appearanceOf({ bodyBuild: "huge", bodyOutfit: 3 })).toMatchObject({ bodyBuild: "average", bodyOutfit: "chiton" });
		expect(appearanceOf({}).bodyBuild).toBe("average");
	});
});

describe("The full body", () => {
	test("has a head the chosen size, in the same place on every figure", () => {
		for (let size = HEAD_SIZE.min; size <= HEAD_SIZE.max; size += 16) {
			const f = figureFor("body", size);
			const head = headGeometry(size);
			expect(f.head?.height).toBeCloseTo(head.height, 0);
			expect(f.height).toBe(Math.round((size * BODY_VIEW.h) / HEAD_VIEW.h));
			expect(f.width).toBeGreaterThan(head.width);
			expect(f.eyeSize).toBeCloseTo(head.eyeSize, 5);
		}
		expect(figureFor("head", 120)).toMatchObject({ width: headGeometry(120).width, height: 120, body: null });
	});

	test("stays inside its own box in every build and pose, hands and feet too", () => {
		const right = BODY_VIEW.x + BODY_VIEW.w;
		const bottom = BODY_VIEW.y + BODY_VIEW.h;
		for (const build of BUILD_IDS)
			for (const pose of POSE_IDS) {
				const b = bodyFor(build, pose);
				const r = b.build.arm;
				for (const a of b.arms)
					for (const p of [a.shoulder, a.elbow, a.hand]) {
						expect(p.x - r).toBeGreaterThan(BODY_VIEW.x);
						expect(p.x + r).toBeLessThan(right);
						expect(p.y - r).toBeGreaterThan(BODY_VIEW.y);
					}
				for (const leg of b.legs) expect(leg.foot.y + 6).toBeLessThan(bottom);
			}
	});

	test("takes its pose from Odysseus' look", () => {
		expect(poseFor("idle", false)).toBe("rest");
		expect(poseFor("sleeping", false)).toBe("rest");
		expect(poseFor("thinking", false)).toBe("thinking");
		expect(poseFor("operating", false)).toBe("thinking");
		expect(poseFor("speaking", false)).toBe("talking");
		expect(poseFor("happy", false)).toBe("talking");
		expect(poseFor("laughing", false)).toBe("talking");
		expect(poseFor("thinking", true)).toBe("waving");
	});

	test("gets the window room it needs at every size, rising away from the bubble", () => {
		for (const size of [HEAD_SIZE.min, 92, 134, HEAD_SIZE.max]) {
			const d = SIZES.small;
			const f = figureFor("body", size);
			for (const above of [false, true]) {
				const room = figureRoom(f.width, f.height, d.pillW, d.pillH, above);
				const layout = { ...DEFAULT_LAYOUT, above };
				const strip = stripFor(layout, room, d.pillH);
				const side = sideFor(room);
				// The figure fits between the stage's top and the pill's bottom (or the pill's top
				// and the stage's bottom), and past the pill's side.
				expect(strip + d.pillH).toBeGreaterThanOrEqual(f.height);
				expect(side * 2 + d.pillW).toBeGreaterThanOrEqual(f.width);
				expect(stageSize(d, strip, side).h).toBeGreaterThan(f.height);
				const shapes = shapesFor(d, layout, { headW: d.pillW, headH: d.pillH, bubbleH: 0, hair: room, hairRoom: room });
				expect(shapes.length).toBeGreaterThan(0);
			}
		}
	});

	test("measures room the same way the head does", () => {
		const h = headGeometry(140);
		expect(figureRoom(h.width, h.height, 60, 40, false)).toEqual(headRoom(140, 60, 40, false));
		expect(figureRoom(h.width, h.height, 60, 40, true)).toEqual(headRoom(140, 60, 40, true));
	});
});

describe("Eyes only", () => {
	test("are bigger than the head's eyes, with room for the brows", () => {
		const e = figureFor("eyes", 100);
		expect(e.eyeSize).toBeGreaterThan(headGeometry(100).eyeSize);
		expect(e.eyes.y).toBeGreaterThan(0);
		expect(e.width).toBeGreaterThan(e.spacing + e.eyeSize);
		expect(e.head).toBeNull();
	});
});
