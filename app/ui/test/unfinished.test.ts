import { expect, test } from "bun:test";
import { endsOnPromise, offersContinue } from "../src/main/unfinished.ts";

// Replies that ended a turn with nothing done, from real chats (mood tags already taken off).
const STALLED = [
	"Chrome is on KICK — I'll check the monitors and move its window to the leftmost display, keeping its maximized state.",
	"I'll do a quick live read of the monitors and Chrome's window, then pull the page title from the window itself.",
	"Chrome's window rect is Left:-7 Right:1543 Maximized=True — that's the primary (DISPLAY1), not the left monitor. Enumerating every top-level window on DISPLAY2 now.",
	"Found Chrome at `C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe` — opening Gmail with that path.",
	"Checking the saved skill first, then I'll save the program-discovery rule if it's missing.",
	"Fair point — I'm literally above it. Let me screenshot the Muse window directly right now.",
	"Found the Muse Chrome window (HWND 5639004, distinct from your other Chrome windows). Closing just that one now.",
	"Those cached scripts only inspect `MainWindowHandle` and don't enumerate secondary windows — writing a full enumeration script that lists every Chrome HWND with its monitor, then closing the background one.",
	"Here's the plan:",
];

const FINISHED = [
	"Done — Chrome is now maximized on your left monitor (DISPLAY2, 1366×768 at X=-1366).",
	"Hey bro, what's up?",
	"I closed the background Chrome window. Want me to close the other one too?",
	"Everything is working, including the left monitor.",
	"Moved it. Let me know if anything else looks off.",
	"Nothing changed.",
	"",
];

test("a reply that ends on an announced step is unfinished", () => {
	for (const text of STALLED) expect([text, endsOnPromise(text)]).toEqual([text, true]);
});

test("a finished answer, a question or a hand-back is not", () => {
	for (const text of FINISHED) expect([text, endsOnPromise(text)]).toEqual([text, false]);
});

test("only the last paragraph counts", () => {
	expect(endsOnPromise("I'll check the monitors.\n\nDone: Chrome is on the left monitor.")).toBe(false);
	expect(endsOnPromise("Chrome is open.\n\nNow closing the other window.")).toBe(true);
});

test("Continue is offered only on a finished prompt reply that stopped on a promise", () => {
	const stalled = { kind: "prompt" as const, text: "Closing it now.", done: true, aborted: false };
	expect(offersContinue(stalled, false)).toBe(true);
	expect(offersContinue(stalled, true)).toBe(false);
	expect(offersContinue({ ...stalled, done: false }, false)).toBe(false);
	expect(offersContinue({ ...stalled, aborted: true }, false)).toBe(false);
	expect(offersContinue({ ...stalled, error: { kind: "network", message: "x" } }, false)).toBe(false);
	expect(offersContinue({ ...stalled, kind: "action" }, false)).toBe(false);
	expect(offersContinue({ ...stalled, text: "Closed it." }, false)).toBe(false);
});
