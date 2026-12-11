// Reading back through the thread from the bar without sending anything. Up or PageUp in an
// empty message box, or the wheel turned up over the bar, opens the transcript (the Ctrl+J view);
// once it is open, the same keys and the wheel over the bar scroll it. Ctrl+J or Esc close it.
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

/** Scrolls the open transcript by `by` pixels (negative is back in time). */
export function scrollTranscript(by: number | ((height: number) => number)) {
	const list = document.querySelector<HTMLElement>(".transcript .list");
	if (!list) return;
	list.scrollBy({ top: typeof by === "number" ? by : by(list.clientHeight) });
}
