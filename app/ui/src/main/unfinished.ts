// Some models end a turn on a promise ("I'll check the monitors…", "— writing a script, then
// closing it") with nothing done. Hermes re-prompts the wordings it knows (its act guard); for the
// rest the reply bubble offers Continue. This decides when: only the reply's last paragraph is read,
// and a reply that asks the user something is never unfinished.

/** Words ending in -ing that are not a step being taken. */
const NOT_STEPS = new Set(["nothing", "something", "anything", "everything", "thing", "string", "morning", "evening", "during", "king", "ring", "bring", "spring", "including", "regarding", "according", "following", "concerning", "considering", "excluding", "pending", "remaining", "missing", "interesting", "amazing", "outstanding"]);

/** "I'll …", "Let me …", "Going to …", "Next, …" and the like. */
const PROMISE = /\b(i['’]ll|i will|i['’]m going to|i am going to|going to|let me|let['’]s|next,? i|now i|i['’]m now|i need to|i should)\b/i;

/** A sentence that opens on an -ing verb ("Closing the Chrome…"), or a clause after a dash or
 * "then" or "now" ("— writing a script", "then closing it"). */
const GERUND = /(?:^|[.!:;]\s+|[—–]\s*|\s-\s+|\b(?:then|now|next|also)\s+|,\s+)([A-Za-z]+ing)\b/gi;

/** The last paragraph of a reply, without markdown emphasis. */
function lastParagraph(text: string): string {
	const paragraphs = text
		.trim()
		.split(/\n\s*\n/)
		.map((p) => p.trim())
		.filter(Boolean);
	return (paragraphs.at(-1) ?? "").replace(/[*_`]/g, "");
}

/** Whether the reply's text ends on a step it announced but never took. */
export function endsOnPromise(text: string): boolean {
	// "Let me know if…" hands the turn back; it isn't a step.
	const last = lastParagraph(text).replace(/\blet me know\b/gi, "");
	if (!last || /\?\s*$/.test(last)) return false;
	if (/(:|…|\.\.\.)\s*$/.test(last)) return true;
	if (PROMISE.test(last)) return true;
	for (const match of last.matchAll(GERUND)) {
		if (!NOT_STEPS.has(match[1].toLowerCase())) return true;
	}
	return false;
}

/** What `offersContinue` reads of a reply. */
export interface ReplyEnd {
	kind: "prompt" | "action";
	text: string;
	done: boolean;
	aborted: boolean;
	error?: unknown;
	permissions?: unknown[];
}

/** Whether a finished reply gets the Continue button. */
export function offersContinue(reply: ReplyEnd, busy: boolean): boolean {
	if (busy || !reply.done || reply.aborted || reply.error || reply.kind !== "prompt") return false;
	return endsOnPromise(reply.text);
}
