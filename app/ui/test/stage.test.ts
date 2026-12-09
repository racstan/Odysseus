import { expect, test } from "bun:test";
import { AUTO_FOLD_MS, BUBBLE_RADIUS, barWidth, bubbleLinger, CHIP_H, collapseAfter, dimsFor, GAP, mayCollapse, SIZES, STRIP, shapesFor, stageSize, wideReasons } from "../src/main/stage.ts";

const small = SIZES.small;
const rightBelow = { alignRight: true, above: false };

test("the stage fits the strip, the widened bar and the tallest bubble", () => {
	expect(stageSize(small)).toEqual({ w: 640, h: STRIP + 56 + GAP + 360 });
});

test("the widened bar is at most half the monitor, and never narrower than the bar", () => {
	expect(dimsFor("small", 1920).wideW).toBe(640);
	expect(dimsFor("medium", 1366).wideW).toBe(683);
	expect(dimsFor("large", 800).wideW).toBe(560);
});

test("a resting pill on the right sits in the stage's top-right corner, under the strip", () => {
	expect(shapesFor(small, rightBelow, { headW: small.pillW, headH: small.pillH, bubbleH: 0 })).toEqual([{ x: 548, y: STRIP, w: 92, h: 56, r: 28 }]);
});

test("the bubble hangs under the bar, or over it low on the screen", () => {
	const below = shapesFor(small, { alignRight: false, above: false }, { headW: small.barW, headH: small.pillH, bubbleH: 120 });
	expect(below).toEqual([
		{ x: 0, y: STRIP, w: 400, h: 56, r: 28 },
		{ x: 0, y: STRIP + 56 + GAP, w: 400, h: 120, r: BUBBLE_RADIUS },
	]);
	const above = shapesFor(small, { alignRight: true, above: true }, { headW: small.pillW, headH: small.pillH, bubbleH: 120 });
	const stage = stageSize(small);
	expect(above[0]).toEqual({ x: 548, y: stage.h - STRIP - 56, w: 92, h: 56, r: 28 });
	expect(above[1]).toEqual({ x: 240, y: stage.h - STRIP - 56 - GAP - 120, w: 400, h: 120, r: BUBBLE_RADIUS });
});

test("scrolled back, the bubble is the wide width, still growing from the eyes' side", () => {
	const right = shapesFor(small, rightBelow, { headW: small.wideW, headH: small.pillH, bubbleH: 300, bubbleW: small.wideW });
	expect(right[1]).toEqual({ x: 0, y: STRIP + 56 + GAP, w: 640, h: 300, r: BUBBLE_RADIUS });
});

test("the floating meter sits in the strip on the pill's far side, at the eyes' end", () => {
	const top = shapesFor(small, rightBelow, { headW: small.barW, headH: small.pillH, bubbleH: 0, stripW: 150 });
	expect(top[1]).toEqual({ x: 640 - 150, y: 0, w: 150, h: CHIP_H, r: CHIP_H / 2 });
	const low = shapesFor(small, { alignRight: false, above: true }, { headW: small.barW, headH: small.pillH, bubbleH: 0, stripW: 150 });
	expect(low[1]).toEqual({ x: 0, y: stageSize(small).h - CHIP_H, w: 150, h: CHIP_H, r: CHIP_H / 2 });
});

test("a long bubble is capped at the stage, where it scrolls", () => {
	const [, bubble] = shapesFor(small, rightBelow, { headW: small.barW, headH: small.pillH, bubbleH: 2000 });
	expect(bubble?.h).toBe(small.bubbleMax);
});

test("the bar and bubble are Wide only while there is a reason", () => {
	const d = dimsFor("medium", 1920);
	expect(wideReasons({ browsing: false })).toEqual([]);
	expect(barWidth(d, wideReasons({ browsing: false }))).toBe(d.barW);
	expect(wideReasons({ browsing: true })).toEqual(["browsing"]);
	expect(barWidth(d, wideReasons({ browsing: true }))).toBe(d.wideW);
});

test("the reply bubble lingers longer for longer replies", () => {
	expect(bubbleLinger("")).toBe(8000);
	expect(bubbleLinger("one two three")).toBe(8360);
	expect(bubbleLinger("word ".repeat(1000))).toBe(30_000);
});

test("auto-collapse waits the set seconds, 30 by default, and never when off", () => {
	expect(collapseAfter(undefined)).toBe(30_000);
	expect(collapseAfter({ autoCollapse: true, collapseSeconds: 180 })).toBe(180_000);
	expect(collapseAfter({ autoCollapse: true, collapseSeconds: 5 })).toBe(5_000);
	expect(collapseAfter({ autoCollapse: true, collapseSeconds: 1800 })).toBe(1_800_000);
	expect(collapseAfter({ autoCollapse: false, collapseSeconds: 30 })).toBeNull();
	// Out of range or missing reads as the default.
	for (const s of [0, 4, 1801, 2.5, Number.NaN]) expect(collapseAfter({ autoCollapse: true, collapseSeconds: s })).toBe(30_000);
	expect(collapseAfter({})).toBe(30_000);
});

test("auto-collapse never folds mid-reply, with the Hermes card up, or with unsent text", () => {
	const quiet = { busy: false, needsHermes: false, bubbleHeld: false, draft: false };
	expect(mayCollapse(quiet)).toBe(true);
	for (const hold of Object.keys(quiet) as (keyof typeof quiet)[]) expect(mayCollapse({ ...quiet, [hold]: true })).toBe(false);
});

test("the auto-collapse fold is slower than closing the bar by hand", () => {
	expect(AUTO_FOLD_MS).toBeGreaterThan(240);
});
