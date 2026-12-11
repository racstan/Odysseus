// Reading back through the thread from the bar without sending anything. Up or PageUp in an
// empty message box, or the wheel turned up over the bar, opens the transcript (the Ctrl+J view);
// once it is open, the same keys and the wheel over the bar scroll it. Ctrl+J or Esc close it, and so
// does stepping down past the newest message (EndGuard).
import type { KeyPress } from "./keys.ts";

/** How a key moves through the thread: a line or a page, up (back) or down. */
export interface BrowseStep {
	dir: -1 | 1;
	page: boolean;
}

/** What a browse step does now: open the transcript, scroll it, or nothing. */
export type Browse = "open" | "scroll" | null;

/** Up, Down, PageUp or PageDown with no modifier in an empty message box; else null (the key is the box's). */
export function browseKey(press: KeyPress, draft: string): BrowseStep | null {
	if (draft !== "" || press.ctrl || press.alt || press.shift || press.meta) return null;
	switch (press.key) {
		case "ArrowUp":
			return { dir: -1, page: false };
		case "ArrowDown":
			return { dir: 1, page: false };
		case "PageUp":
			return { dir: -1, page: true };
		case "PageDown":
			return { dir: 1, page: true };
		default:
			return null;
	}
}

/** Pixels a step scrolls a list `height` tall: a line, or most of a page. */
export function browseDistance(step: BrowseStep, height: number): number {
	return step.dir * (step.page ? Math.max(40, Math.round(height * 0.85)) : 40);
}

/** A wheel gesture is a run of wheel events less than this far apart. */
export const GESTURE_GAP_MS = 250;

/** Whether a list is scrolled to its newest message. */
export function atEnd(list: { scrollTop: number; clientHeight: number; scrollHeight: number }): boolean {
	return list.scrollHeight - list.scrollTop - list.clientHeight <= 2;
}

/** Decides when stepping down past the newest message closes the transcript: a key press at the
 * end, or a wheel gesture that began at the end. A flick that only coasts into the end does not
 * close it; the next one does. */
export class EndGuard {
	#last = Number.NEGATIVE_INFINITY;
	#startedAtEnd = false;

	step(down: boolean, end: boolean, now: number, wheel: boolean): boolean {
		if (!wheel) return down && end;
		if (now - this.#last > GESTURE_GAP_MS) this.#startedAtEnd = end;
		this.#last = now;
		if (!end) this.#startedAtEnd = false;
		return down && end && this.#startedAtEnd;
	}
}

export const endGuard = new EndGuard();

/** Scrolls the open transcript by `by` pixels (negative is back in time). "end" when the step goes
 * down past the newest message (EndGuard): the caller closes the transcript instead. */
export function scrollTranscript(by: number | ((height: number) => number), wheel: boolean): "end" | null {
	const list = document.querySelector<HTMLElement>(".transcript .list");
	if (!list) return null;
	const px = typeof by === "number" ? by : by(list.clientHeight);
	if (endGuard.step(px > 0, atEnd(list), performance.now(), wheel)) return "end";
	list.scrollBy({ top: px });
	return null;
}
