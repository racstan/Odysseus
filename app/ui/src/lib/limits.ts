// What Hermes can't do yet, in the words the UI uses: the notes shown where each limit is met
// (the bar, Settings > Hermes > Thinking) and the list in Settings > Hermes. docs/ARCHITECTURE.md
// has the technical side (the "Hermes limit" notes); docs/USING.md and README.md repeat the list.

/** The greyed Stop's hover text while the reply was taken back after Hermes's connection restarted. */
export const STOP_RESUMED =
	"Hermes can't stop this reply: it was picked up again after Hermes's connection restarted, and Hermes only stops replies it started on this connection. It ends on its own.";

/** In the bar, where the model would be, before a new chat's first reply. */
export const MODEL_PENDING = "Model shown after the first reply";
export const MODEL_PENDING_HINT = "Hermes says which model a new chat uses only once it has answered once.";

/** By the thinking select in Settings while no chat is open. */
export const THINKING_COPY =
	"No chat is open, so Hermes can't list its levels: these are Odysseus's copy of them, and your model may not take every one.";

export interface Limit {
	title: string;
	detail: string;
}

/** Settings > Hermes > "What Hermes can't do yet", in this order. */
export const HERMES_LIMITS: Limit[] = [
	{
		title: "Stop a reply picked up after a reconnect",
		detail: "If Hermes's connection restarts while it answers, the reply carries on and shows again, but Stop is greyed until it ends.",
	},
	{
		title: "Name a new chat's model before it answers",
		detail: "The bar shows the model after the chat's first reply.",
	},
	{
		title: "List thinking levels with no chat open",
		detail: "Settings then offers Odysseus's own copy of Hermes's levels.",
	},
	{
		title: "Voice",
		detail: "Talking to Odysseus and hearing replies come back in the next version, through Hermes's own speech (TTS).",
	},
	{
		title: "Winku features Hermes has no part for",
		detail: "Visuals (charts and pages drawn into a reply), memory undo, clipboard history and hold-to-talk are left out until Hermes offers them.",
	},
];

/** A reply that may be stopped: one is running and it wasn't picked up again after a reconnect. */
export function canStop(busy: boolean, reply: { resumed?: boolean; done?: boolean } | null): boolean {
	return busy && !(reply?.resumed && !reply.done);
}
