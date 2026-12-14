// The main window's interaction state: pill ↔ bar ↔ transcript, the current reply and its
// bubble, chips, toasts and the eyes. Hermes events (lib/protocol.ts) and shell `ui` events come
// in here; components render it.
import type {
	ErrorKind,
	Event as HermesEvent,
	HermesState,
	ImageAttachment,
	PermissionOption,
	SlashCatalog,
	ThinkingLevel,
	TranscriptItem,
} from "../lib/protocol.ts";
import { pathsText, toAttachment } from "../lib/dropimage.ts";
import { EyeController } from "../lib/eyes/controller.svelte.ts";
import { defaultMotion } from "../lib/eyes/motion.ts";
import { applyAppearance } from "../lib/appearance.svelte.ts";
import { restingTint } from "../lib/appearance.ts";
import { asMood, fallbackLook, lidFor, saysThanks } from "../lib/eyes/look.ts";
import type { Settings } from "../lib/settings.ts";
import { type DroppedImage, newId, onCaret, onHermes, onPointerNear, onSettingsChanged, onUi, shell, type UiEvent, type WindowMode } from "../lib/shell.ts";
import type { Layout } from "../lib/shell.ts";
import { odysseusKey, type KeyPress } from "./keys.ts";
import type { Browse } from "./browse.ts";
import { AUTO_FOLD_MS, bubbleLinger, collapseAfter, DEFAULT_LAYOUT, mayCollapse, type Dims, type Drawn, dimsFor, shapesFor, sideFor, stageSize, stripFor } from "./stage.ts";
import { addReasoning, foldReasoning, type ReasoningState } from "./reasoning.ts";
import {
	applySlashCompletion,
	detectSlashTrigger,
	findRetiredNotice,
	formatSlashHelp,
	isBusyAllowedHermesCommand,
	mergeSlashCatalog,
	parseCommandInvocation,
	resolveSettingsSection,
	SETTINGS_SECTIONS,
	type LocalCommandId,
	type SlashCandidate,
	type SlashDefinition,
	type SlashTrigger,
} from "./slash.ts";

export interface LiveTool {
	toolCallId: string;
	name: string;
	summary: string;
	ok: boolean | null;
	/** A small screenshot of what Hermes saw (computer use). */
	image?: string;
}

export interface Reply extends ReasoningState {
	id: string;
	kind: "prompt" | "action";
	/** The action's name, for action replies. */
	title?: string;
	text: string;
	done: boolean;
	aborted: boolean;
	tools: LiveTool[];
	/** When it was asked. Thread rows older than this are the conversation before it. */
	startedAt?: number;
	/** What the user asked, shown above the reply when scrolling back. */
	ask?: { text: string; images: number };
	/** Messages the user sent while this reply ran (steers): the reply keeps its id. */
	steers?: string[];
	error?: { kind: ErrorKind | "action"; message: string };
	permissions?: PermissionAsk[];
	/** Taken back after Hermes's connection restarted (`reply_resumed`): Hermes can't stop it. */
	resumed?: boolean;
}

/** A prompt reply with no text or tools yet. */
function emptyReply(id: string, extra: Partial<Reply>): Reply {
	return { id, kind: "prompt", text: "", done: false, aborted: false, tools: [], ...extra };
}

/** Hermes asks before running something. One button per option, in Hermes's order. */
export interface PermissionAsk {
	requestId: string;
	title: string;
	detail?: string;
	options: PermissionOption[];
	/** The option picked, or null once dismissed (Esc). */
	decided?: { optionId: string | null; label: string };
}

export interface Toast {
	text: string;
	action?: { label: string; run: () => void };
	until: number;
}

/** Hermes's offer to reuse the user's own Hermes model and keys, asked once (localStorage). */
const OFFER_KEY = "odysseus.credentialsOffer";

const UNDO_MS = 5000;
/** How long typing `/` waits before asking Hermes for the slash catalog again after a failed load. */
const SLASH_RETRY_MS = 15_000;
/** Stop pressed again within this long does nothing more: the first press is still on its way. */
const STOP_AGAIN_MS = 5_000;
/** How long the bar says a steer reached Hermes. */
const STEER_NOTE_MS = 6_000;

/** The eyes' motion tuning: fixed, not a setting. */
const MOTION = defaultMotion();

export class MainState {
	readonly eyes = new EyeController();

	settings: Settings | null = $state(null);
	/** Where the shell is with Hermes; null until its first status arrives. */
	hermes: HermesState | null = $state(null);
	/** "Use the model and keys from your own Hermes?" is showing. */
	offerOpen = $state(false);
	/** Copying is under way (the card shows it). */
	offerBusy = $state(false);
	/** The thread's reasoning effort and the choices Hermes offers; null until `thinking_changed`. */
	thinkingLevel: ThinkingLevel | null = $state(null);
	thinkingLevels: ThinkingLevel[] = $state([]);
	/** The model the thread uses, as `provider:model`; empty until Hermes says (`model_changed`). */
	threadModel = $state("");
	/** A new chat is opening (Hermes takes a few seconds): the + button waits, disabled. */
	clearing = $state(false);
	mode: WindowMode = $state("pill");
	/** An auto-collapse fold is playing: slower close, and the eyes settle. */
	folding = $state(false);
	contextPercent: number | null = $state(null);
	reply: Reply | null = $state(null);
	busy = $state(false);
	/** The reply Stop was pressed for, and when: it says Stopping… until it ends. */
	stopAsked: { id: string; at: number } | null = $state(null);
	/** Steers on their way to Hermes: the reply says Steering… meanwhile. */
	steersSending = $state(0);
	/** Hermes took the last steer (it reads it after its current step): said for a moment. */
	steerNoted = $state(false);
	#steerNoteTimer: ReturnType<typeof setTimeout> | undefined;
	transcript: TranscriptItem[] = $state([]);
	transcriptLoading = $state(false);
	selectionChip: string | null = $state(null);
	imageChip: ImageAttachment | null = $state(null);
	/** Text for the message box to take in (paths of dropped files); Head.svelte adds it and clears this. */
	insert: string | null = $state(null);
	/** Where the pointer is, logical px from the window's top-left, while the eyes follow it. */
	pointer: { x: number; y: number } | null = $state(null);
	toast: Toast | null = $state(null);
	/** The hotkey prefix is held alone: show what each key does. */
	hotkeyHints = $state(false);
	/** Bumped to ask the input to take focus. */
	focusTick = $state(0);
	/** Height of the message box's content (attachments and text), which the bar grows to fit. */
	inputH = $state(0);
	/** The message, typed, has reached the meter and thinking level: they float off
	 * the bar to give it the room. */
	crowded = $state(false);
	/** Odysseus is gliding to the pointer ("Bring Odysseus here"), and which way it is going. */
	travelling: { dx: number; dy: number } | null = $state(null);
	/** It has just arrived: the eyes settle with a wobble. */
	arrived = $state(false);
	/** Version of an update that is downloaded or available; the eyes show a dot. */
	updateReady: string | null = $state(null);
	/** Which way the bar and bubble grow from the pill. */
	layout: Layout = $state(DEFAULT_LAYOUT);
	/** The reply bubble under the resting pill (actions, errors). The open bar always shows its reply. */
	bubbleOpen = $state(false);
	/** Current text and caret offset in the bar's input, shared for slash autocomplete. */
	draftText = $state("");
	draftCursor = $state(0);
	/** Caret offset requested after inserting a slash completion; cleared by Head.svelte. */
	pendingCursor: number | null = $state(null);
	/** Hermes's slash-command, skill, plugin and retired catalog from gateway `commands.catalog`. */
	slashCatalog: SlashCatalog | null = $state(null);
	/** Draft text at which the user dismissed the slash dropdown via Esc. */
	slashDismissedText: string | null = $state(null);
	/** Highlighted row index in the slash menu. */
	slashIndex = $state(0);

	/** Hermes is not ready: the bar shows the status card and cannot send. */
	readonly needsHermes: boolean = $derived(this.hermes !== null && this.hermes.state !== "ready");
	/** The status card (or the one-time credentials offer) is what the bar shows. */
	readonly showsStatus: boolean = $derived(this.needsHermes || this.offerOpen);
	readonly thinking: ThinkingLevel = $derived(this.thinkingLevel ?? "medium");
	readonly tint: string = $derived(restingTint(this.thinking, this.settings?.eyes.eyeColour, this.settings?.eyes.customColour));
	readonly lid: number = $derived(lidFor(this.contextPercent));
	readonly dims: Dims = $derived(dimsFor(this.settings?.eyes.size, typeof screen === "undefined" ? Infinity : screen.availWidth));
	readonly slashDefinitions: SlashDefinition[] = $derived(mergeSlashCatalog(this.slashCatalog, this.thinkingLevels));
	readonly slashTrigger: SlashTrigger | null = $derived.by(() => {
		if (this.mode === "pill" || this.showsStatus || this.needsHermes) return null;
		if (this.slashDismissedText !== null && this.slashDismissedText === this.draftText) return null;
		return detectSlashTrigger(this.draftText, this.draftCursor, this.slashDefinitions);
	});
	readonly slashMenuOpen: boolean = $derived(this.slashTrigger !== null && this.slashTrigger.candidates.length > 0);
	readonly activeSlashIndex: number = $derived(
		this.slashTrigger ? Math.min(this.slashIndex, Math.max(0, this.slashTrigger.candidates.length - 1)) : 0,
	);
	/** The conversation before the current reply: what scrolling back in the bubble shows. */
	readonly older: TranscriptItem[] = $derived.by(() => {
		const reply = this.reply;
		if (!reply) return [];
		const cut = reply.startedAt;
		const rows = this.transcript.filter((item) => !item.id.startsWith("local-") && (cut === undefined || item.at < cut));
		if (!reply.ask) return rows;
		const at = cut ?? Date.now();
		const steers = (reply.steers ?? []).map((text, i): TranscriptItem => ({ kind: "user", id: `steer-${reply.id}-${i}`, text, images: 0, steered: true, at }));
		return [...rows, { kind: "user", id: `ask-${reply.id}`, ...reply.ask, at }, ...steers];
	});

	#lastUserText = "";
	/** Replace actions in flight: their text is pasted by the shell, not shown. */
	readonly #replaceActions = new Set<string>();
	readonly #replaceResults = new Map<string, string>();
	#toastTimer: ReturnType<typeof setTimeout> | undefined;
	#bubbleTimer: ReturnType<typeof setTimeout> | undefined;
	#bubbleHeld = false;
	#idleTimer: ReturnType<typeof setTimeout> | undefined;
	#foldTimer: ReturnType<typeof setTimeout> | undefined;
	#slashLoading = false;
	#slashLoaded = false;
	/** When the last catalog load failed: typing `/` retries only after a pause, not per keystroke. */
	#slashFailedAt = 0;
	/** The user moved the slash highlight with the keyboard since the draft last changed. */
	#slashNavigated = false;

	async init() {
		await Promise.all([
			onHermes((e) => this.#onHermes(e)),
			onUi((e) => this.#onUi(e)),
			onSettingsChanged((s) => this.#onSettings(s)),
			onCaret((at) => this.eyes.caretAt(at)),
			onPointerNear(() => this.eyes.touch()),
		]);
		const settings = await shell.settingsGet();
		// The shell may have reported before this window was listening.
		void shell
			.hermesStatus()
			.then((status) => {
				if (status && this.hermes === null) this.#onHermes({ type: "status", ...status });
			})
			.catch(() => {});
		void shell
			.updateStatus()
			.then((s) => {
				if ((s.state === "ready" || s.state === "available") && s.version) this.updateReady = s.version;
			})
			.catch(() => {});
		this.settings = settings;
		this.#applyEyeEffects(settings);
		applyAppearance(settings);
		const layout = await shell.windowLayout().catch(() => null);
		if (layout) this.layout = layout;
	}

	// ── window ──

	async summon() {
		this.eyes.touch();
		clearTimeout(this.#foldTimer);
		this.folding = false;
		if (this.mode === "pill") await this.#setMode("bar");
		this.focusTick += 1;
	}

	/** Files landed on Odysseus: the first picture is attached, every other path goes in the message. */
	async #onDrop(image: DroppedImage | null, paths: string[]) {
		const rest = [...paths];
		if (image) {
			try {
				this.imageChip = await toAttachment(image);
			} catch {
				rest.unshift(image.path);
			}
		}
		if (rest.length) this.insert = pathsText(rest);
		this.eyes.dropped();
		await this.summon();
	}

	async hide() {
		await this.#fold();
		this.selectionChip = null;
		this.imageChip = null;
	}

	/** Back to the resting pill. Unlike `hide`, attachments stay for the next summon. */
	async #fold() {
		this.bubbleOpen = false;
		clearTimeout(this.#bubbleTimer);
		await this.#setMode("pill");
	}

	/** Something happened over the open bar: start the idle countdown again. */
	nudge() {
		this.#armIdle();
	}

	/** Auto-collapse (SPEC §3): the open bar folds to the pill after the set time with nothing
	 * happening. A reply, the Hermes card, the pointer on the bubble or unsent text holds it open,
	 * and the countdown starts over. */
	#armIdle() {
		clearTimeout(this.#idleTimer);
		const after = collapseAfter(this.settings?.eyes);
		if (this.mode === "pill" || after === null) return;
		this.#idleTimer = setTimeout(() => {
			if (this.mode === "pill") return;
			if (!this.#mayCollapse()) return this.#armIdle();
			void this.#autoFold();
		}, after);
	}

	/** The message box has text (true) or is empty (false): the open bar does not fold over a draft. */
	setDraft(draft: boolean) {
		this.#draft = draft;
	}
	#draft = false;

	#mayCollapse(): boolean {
		return mayCollapse({ busy: this.busy, needsHermes: this.showsStatus, bubbleHeld: this.#bubbleHeld, draft: this.#draft || this.draftText.trim().length > 0 });
	}

	async loadSlashCatalog(force = false) {
		if (this.#slashLoading) return;
		if (!force && this.#slashLoaded) return;
		if (!force && Date.now() - this.#slashFailedAt < SLASH_RETRY_MS) return;
		this.#slashLoading = true;
		try {
			const res = await shell.call<SlashCatalog>({ type: "slash_catalog" });
			if (res && Array.isArray(res.commands)) {
				this.slashCatalog = {
					commands: res.commands,
					retired: res.retired ?? {},
				};
				this.#slashLoaded = true;
				this.#slashFailedAt = 0;
			}
		} catch {
			this.#slashFailedAt = Date.now();
			// Retried next time `/` is typed or Hermes emits ready/settings_changed.
		} finally {
			this.#slashLoading = false;
		}
	}

	setDraftInput(text: string, cursor = text.length) {
		const changed = text !== this.draftText;
		this.draftText = text;
		this.draftCursor = Math.max(0, Math.min(cursor, text.length));
		if (changed) {
			this.slashIndex = 0;
			this.#slashNavigated = false;
			if (this.slashDismissedText !== null && text !== this.slashDismissedText) {
				this.slashDismissedText = null;
			}
		}
		if (text.includes("/") && !this.#slashLoaded && !this.needsHermes) {
			void this.loadSlashCatalog();
		}
	}

	dismissSlash() {
		this.slashDismissedText = this.draftText;
		this.slashIndex = 0;
	}

	moveSlashSelection(delta: number, wrap = true) {
		const count = this.slashTrigger?.candidates.length ?? 0;
		if (count === 0) return;
		const cur = this.activeSlashIndex;
		this.#slashNavigated = true;
		if (wrap) {
			this.slashIndex = (((cur + delta) % count) + count) % count;
		} else {
			this.slashIndex = Math.max(0, Math.min(count - 1, cur + delta));
		}
	}

	pickSlashCandidate(candidate?: SlashCandidate, mode: "complete" | "enter" = "enter") {
		const trigger = this.slashTrigger;
		if (!trigger) return;
		if (mode === "enter" && !candidate && trigger.bareRuns && !this.#slashNavigated) {
			this.#submitFromMenu(this.draftText.trimEnd(), this.draftText.trimEnd().length);
			return;
		}
		const chosen = candidate ?? trigger.candidates[this.activeSlashIndex];
		if (!chosen) return;

		if (mode === "enter" && chosen.submitOnEnter) {
			const completed = applySlashCompletion(this.draftText, trigger, chosen, { trailingSpace: false });
			this.#submitFromMenu(completed.text, completed.cursor);
			return;
		}

		const completed = applySlashCompletion(this.draftText, trigger, chosen, {
			trailingSpace: chosen.hasSubcommands || !chosen.submitOnEnter || trigger.stage === "inline-skill",
		});
		this.draftText = completed.text;
		this.draftCursor = completed.cursor;
		this.pendingCursor = completed.cursor;
		this.slashDismissedText = null;
		this.slashIndex = 0;
		this.focusTick += 1;
	}

	/** Runs `text` from the slash menu; a refused command stays in the bar with the menu closed. */
	#submitFromMenu(text: string, cursor: number) {
		void this.submit(text).then((accepted) => {
			if (!accepted) {
				this.draftText = text;
				this.draftCursor = cursor;
				this.pendingCursor = cursor;
				this.slashDismissedText = text;
			}
		});
	}

	/** The gentle fold: `folding` slows the bar's close and has the eyes settle (Head.svelte). */
	async #autoFold() {
		clearTimeout(this.#foldTimer);
		this.folding = true;
		this.#foldTimer = setTimeout(() => {
			this.folding = false;
		}, AUTO_FOLD_MS + 200);
		await this.#fold();
	}

	/** The window is the stage around the pill; tell the shell what is drawn on it. */
	async reportShape(dims: Dims, drawn: Drawn) {
		const strip = stripFor(this.layout, drawn.hairRoom, dims.pillH);
		const side = sideFor(drawn.hairRoom);
		const stage = stageSize(dims, strip, side);
		const layout = await shell.windowShape(stage.w, stage.h, strip, side, shapesFor(dims, this.layout, drawn)).catch(() => null);
		if (layout && (layout.alignRight !== this.layout.alignRight || layout.above !== this.layout.above || (layout.room ?? true) !== (this.layout.room ?? true))) this.layout = layout;
	}

	/** Show something without opening the bar: under the resting pill it goes in the bubble. */
	#surface() {
		if (this.mode !== "pill") return;
		clearTimeout(this.#bubbleTimer);
		this.bubbleOpen = true;
	}

	/** The pointer is over the bubble: keep it until it leaves. */
	holdBubble(held: boolean) {
		this.#bubbleHeld = held;
		if (held) clearTimeout(this.#bubbleTimer);
		else this.#armBubble();
	}

	/** Once a reply under the pill is finished, let the bubble go after a while.
	 * With the bar open, the idle countdown starts over instead. */
	#armBubble() {
		this.#armIdle();
		clearTimeout(this.#bubbleTimer);
		if (this.mode !== "pill" || !this.bubbleOpen || this.busy || this.#bubbleHeld) return;
		const linger = this.#asking() ? null : bubbleLinger(this.reply?.text ?? "");
		if (linger === null) return;
		this.#bubbleTimer = setTimeout(() => {
			this.bubbleOpen = false;
		}, linger);
	}

	async toggleTranscript() {
		if (this.mode === "transcript") {
			await this.#setMode("bar");
		} else {
			await this.#setMode("transcript");
			await this.loadTranscript();
		}
		this.focusTick += 1;
	}

	/** A step back (dir -1) or forward through the thread from the bar, without sending anything
	 * (browse.ts): back from the open bar opens the transcript; with it open, the caller scrolls it.
	 * Nothing while the pill rests, the Hermes card shows or the slash menu has the keys. */
	browse(dir: -1 | 1): Browse {
		if (this.showsStatus || this.slashMenuOpen) return null;
		if (this.mode === "transcript") return "scroll";
		if (this.mode !== "bar" || dir > 0) return null;
		void this.toggleTranscript();
		return "open";
	}

	async #setMode(mode: WindowMode) {
		this.mode = mode;
		this.#armIdle();
		await shell.windowMode(mode);
	}

	/** A permission prompt is waiting for an answer. */
	#asking(): PermissionAsk | undefined {
		return this.reply?.permissions?.find((ask) => !ask.decided);
	}

	/** Esc: dismisses the slash menu; else a permission prompt; else stops the reply; else hides the bar (SPEC §5). */
	async escape() {
		if (this.slashMenuOpen) {
			this.dismissSlash();
			return;
		}
		const ask = this.#asking();
		if (ask) {
			await this.decidePermission(ask, null);
			return;
		}
		if (this.busy) {
			await this.stop();
			return;
		}
		await this.hide();
	}

	/** Whether Stop works now: something runs. */
	get stoppable(): boolean {
		return this.busy;
	}

	/** Stop was pressed for the reply that runs, which hasn't ended yet. */
	get stopping(): boolean {
		return this.busy && this.stopAsked !== null && this.stopAsked.id === (this.reply?.id ?? "");
	}

	/** What the running reply is doing on the user's word, for the line above it; null when nothing. */
	get replyStatus(): string | null {
		if (!this.busy) return null;
		if (this.stopping) return "Stopping…";
		if (this.steersSending > 0) return "Steering…";
		if (this.steerNoted) return "Steered: Hermes reads it after its current step";
		return null;
	}

	/** Stops the work in hand, like Esc. The shell cancels it through ACP, and through Hermes's
	 *  gateway when ACP can't. Presses while the first is on its way send nothing more. */
	async stop() {
		if (!this.busy) return;
		const id = this.reply?.id ?? "";
		const asked = this.stopAsked;
		if (asked && asked.id === id && Date.now() - asked.at < STOP_AGAIN_MS) return;
		this.stopAsked = { id, at: Date.now() };
		await shell.send({ type: "cancel" }).catch((error) => this.showToast(String(error)));
	}

	/** Odysseus' keys, pressed in the bar: true if the key was Odysseus'. */
	key(press: KeyPress): boolean {
		this.nudge();
		const action = odysseusKey(press);
		if (action === "escape") void this.escape();
		else if (action === "transcript") void this.toggleTranscript();
		return action !== null;
	}

	// ── conversation ──

	/** The reply's Continue button (unfinished.ts): sends "Continue" as a message of its own, and
	 * keeps what the user was typing, with its attachments, for their own next message. */
	async continueReply(): Promise<void> {
		if (this.busy) return;
		const draft = this.draftText;
		const selection = this.selectionChip;
		const image = this.imageChip;
		this.selectionChip = null;
		this.imageChip = null;
		await this.submit("Continue");
		if (draft && !this.draftText) this.setDraftInput(draft, draft.length);
		this.selectionChip ??= selection;
		this.imageChip ??= image;
	}

	async submit(text: string): Promise<boolean> {
		const trimmed = text.trim();
		if (!trimmed && !this.imageChip) {
			this.setDraftInput("", 0);
			return true;
		}

		const retired = findRetiredNotice(trimmed, this.slashCatalog);
		if (retired) {
			this.setDraftInput("", 0);
			this.showToast(retired);
			return true;
		}

		const parsed = parseCommandInvocation(trimmed);
		if (parsed) {
			if (parsed.localId) {
				const outcome = await this.#runLocalSlashCommand(parsed.localId, parsed.args);
				if (outcome === "refused") return false;
				return true;
			}
			if (isBusyAllowedHermesCommand(parsed.command)) {
				if (!this.busy) {
					this.showToast("Nothing is running to steer right now.");
					return false;
				}
				if (!parsed.args) {
					this.showToast("Add a message after /steer to redirect the reply.");
					return false;
				}
			} else if (this.busy) {
				this.showToast(`Finish or stop the current reply before running ${parsed.command}.`);
				return false;
			}
		}

		this.setDraftInput("", 0);
		const id = newId("p");
		const startedAt = Date.now();
		// A message sent while a reply runs is a steer: the shell redirects the reply (ACP /steer).
		const steering = this.busy;
		this.#lastUserText = trimmed;
		this.eyes.touch();
		const now = await shell.nowLine().catch(() => undefined);
		const selection = this.selectionChip;
		const prompt = selection ? `${trimmed}\n\nSelected text:\n"""\n${selection}\n"""` : trimmed;
		const images = this.imageChip ? [this.imageChip] : undefined;
		this.selectionChip = null;
		this.imageChip = null;
		this.setDraft(false);
		// A steer feeds the running reply: it keeps its id and every later event belongs to it. The
		// new id is only for the shell's Result.
		const running = steering ? this.reply : null;
		if (running) running.steers = [...(running.steers ?? []), prompt];
		else this.reply = emptyReply(id, { startedAt, ask: { text: prompt, images: images?.length ?? 0 } });
		this.busy = true;
		this.eyes.setActivity("thinking");
		if (this.mode === "transcript") {
			const row: TranscriptItem = steering
				? { kind: "user", id: `local-${id}`, text: prompt, images: images?.length ?? 0, steered: true, at: Date.now() }
				: { kind: "user", id: `local-${id}`, text: prompt, images: images?.length ?? 0, at: Date.now() };
			this.transcript = [...this.transcript, row];
		} else void this.loadTranscript();
		if (running) this.steersSending += 1;
		try {
			await shell.send({ type: "prompt", id, text: prompt, now, images });
			if (running) this.#noteSteer();
		} catch (error) {
			if (running) this.showToast(String(error));
			else this.#failed(id, String(error));
		} finally {
			if (running) this.steersSending = Math.max(0, this.steersSending - 1);
		}
		return true;
	}

	/** Hermes took a steer: the reply says so for a moment. */
	#noteSteer() {
		this.steerNoted = true;
		clearTimeout(this.#steerNoteTimer);
		this.#steerNoteTimer = setTimeout(() => (this.steerNoted = false), STEER_NOTE_MS);
	}

	async #runLocalSlashCommand(localId: LocalCommandId, args: string): Promise<"ok" | "refused"> {
		switch (localId) {
			case "clear":
				this.setDraftInput("", 0);
				await this.clear();
				return "ok";
			case "stop":
				this.setDraftInput("", 0);
				if (this.busy) await this.stop();
				else this.showToast("Nothing is running right now.");
				return "ok";
			case "history":
				this.setDraftInput("", 0);
				await shell.openWindow("history").catch((e) => this.showToast(String(e)));
				return "ok";
			case "transcript":
				this.setDraftInput("", 0);
				await this.toggleTranscript();
				return "ok";
			case "settings": {
				if (args) {
					const section = resolveSettingsSection(args);
					if (!section) {
						this.showToast(`Unknown Settings section "${args}". Try: ${SETTINGS_SECTIONS.join(", ")}`);
						return "refused";
					}
					this.setDraftInput("", 0);
					await shell.openWindow("settings", section).catch((e) => this.showToast(String(e)));
				} else {
					this.setDraftInput("", 0);
					await shell.openWindow("settings").catch((e) => this.showToast(String(e)));
				}
				return "ok";
			}
			case "thinking": {
				if (this.busy) {
					this.showToast("Wait for the current reply to finish before changing the thinking level.");
					return "refused";
				}
				if (!args) {
					this.setDraftInput("", 0);
					if (this.thinkingLevel && this.thinkingLevels.length >= 2) {
						await this.cycleThinking();
					} else {
						this.showToast(
							this.thinkingLevel
								? `Thinking level: ${this.thinkingLevel}`
								: "Thinking level is controlled by Hermes.",
						);
					}
					return "ok";
				}
				const wanted = args.toLowerCase().split(/\s+/)[0] as ThinkingLevel;
				if (this.thinkingLevels.length > 0 && !this.thinkingLevels.includes(wanted)) {
					this.showToast(`Choose one of: ${this.thinkingLevels.join(", ")}`);
					return "refused";
				}
				this.setDraftInput("", 0);
				await this.setThinking(wanted);
				return "ok";
			}
			case "screenshot":
				this.setDraftInput("", 0);
				await this.captureScreenshot();
				return "ok";
			case "close":
				this.setDraftInput("", 0);
				await this.hide();
				return "ok";
			case "hide":
				this.setDraftInput("", 0);
				await this.hideOdysseus();
				return "ok";
			case "help":
				this.setDraftInput("", 0);
				if (this.busy) {
					this.showToast("Type / to search commands; Esc stops the current reply.");
				} else {
					this.reply = {
						id: newId("help"),
						kind: "action",
						title: "Slash commands",
						text: formatSlashHelp(this.slashDefinitions),
						done: true,
						aborted: false,
						tools: [],
					};
					this.nudge();
				}
				return "ok";
		}
	}

	async setThinking(level: ThinkingLevel) {
		try {
			await shell.call({ type: "set_thinking", level });
			this.showToast(`Thinking level: ${level}`);
		} catch (error) {
			this.showToast(`Couldn't change the thinking level: ${String(error)}`);
		}
	}

	async captureScreenshot() {
		try {
			this.imageChip = await shell.screenshot();
			this.focusTick += 1;
		} catch (error) {
			this.showToast(`Couldn't capture a screenshot: ${String(error)}`);
		}
	}

	async hideOdysseus() {
		const current = this.settings ?? (await shell.settingsGet().catch(() => null));
		if (current) {
			const next: Settings = { ...current, eyes: { ...current.eyes, hidden: true } };
			this.settings = next;
			try {
				this.settings = await shell.settingsSet(next);
			} catch (error) {
				this.showToast(`Couldn't hide Odysseus: ${String(error)}`);
			}
		}
		await this.hide();
	}

	/** A command could not even be sent (Hermes is not running): show why where the reply would be. */
	#failed(id: string, message: string) {
		this.eyes.error();
		this.reply = emptyReply(id, { done: true, error: { kind: "hermes", message } });
		this.busy = false;
		this.#surface();
		this.#armBubble();
	}

	async loadTranscript() {
		this.transcriptLoading = true;
		try {
			this.transcript = await shell.call<TranscriptItem[]>({ type: "transcript" });
		} catch {
			this.transcript = [];
		} finally {
			this.transcriptLoading = false;
		}
	}

	async clear() {
		if (this.clearing) return;
		this.clearing = true;
		try {
			if (this.busy) await this.stop();
			await shell.call({ type: "clear" });
		} catch (error) {
			this.showToast(String(error));
			return;
		} finally {
			this.clearing = false;
		}
		this.reply = null;
		this.transcript = [];
		this.eyes.cleared();
		this.showToast("Started a new thread");
	}

	/** The thinking level hotkey: the next level Hermes offered, said in a toast once Hermes takes
	 *  it (the level is shown in Settings, not the bar); a refusal (Hermes is busy with a reply) says why. */
	async cycleThinking() {
		const levels = this.thinkingLevels;
		if (this.thinkingLevel === null || levels.length < 2) return;
		const next = levels[(levels.indexOf(this.thinkingLevel) + 1) % levels.length] ?? levels[0];
		if (next === undefined) return;
		try {
			await shell.call({ type: "set_thinking", level: next });
			this.showToast(`Thinking level: ${next}`);
		} catch (error) {
			this.showToast(`Couldn't change the thinking level: ${String(error)}`);
		}
	}

	/** Answer a permission prompt: an option's id, or null for dismissed. */
	async decidePermission(ask: PermissionAsk, optionId: string | null) {
		if (ask.decided) return;
		const option = ask.options.find((o) => o.id === optionId);
		ask.decided = { optionId, label: option?.label ?? "Dismissed" };
		this.eyes.permissionAnswered();
		await shell.answer({ requestId: ask.requestId, optionId }).catch(() => {});
	}

	showToast(text: string, action?: Toast["action"]) {
		clearTimeout(this.#toastTimer);
		this.toast = { text, action, until: Date.now() + UNDO_MS };
		this.#toastTimer = setTimeout(() => {
			this.toast = null;
		}, UNDO_MS);
	}

	async openSettings() {
		await shell.openWindow("settings");
	}

	// ── Hermes status ──

	/** Start Hermes again ("Try again"). */
	async restart() {
		await shell.call({ type: "restart" }).catch(() => {});
	}

	/** Once, when Hermes is ready (or on an auth error): is there a Hermes of the user's own to copy from? */
	async #checkOffer(force: boolean) {
		if (!force && localStorage.getItem(OFFER_KEY) !== null) return;
		try {
			const { available } = await shell.call<{ available: boolean }>({ type: "credentials_offer" });
			if (available) this.offerOpen = true;
		} catch {
			// Nothing to offer while the bridge is not answering.
		}
	}

	/** "Copy them": the shell copies the model and keys and restarts Hermes. */
	async copyCredentials() {
		this.offerBusy = true;
		try {
			await shell.call({ type: "credentials_copy" });
			localStorage.setItem(OFFER_KEY, "copied");
			this.offerOpen = false;
		} catch (error) {
			this.showToast(`Could not copy: ${String(error)}`);
		} finally {
			this.offerBusy = false;
		}
	}

	/** "Not now". */
	dismissOffer() {
		localStorage.setItem(OFFER_KEY, "dismissed");
		this.offerOpen = false;
	}

	// ── incoming ──

	#applyEyeEffects(settings: Settings) {
		// Always lively (SPEC §4): no switches; the OS "reduce motion" setting and hiding still apply.
		this.eyes.configure({ effects: "lively", motion: MOTION, hidden: settings.eyes.hidden });
	}

	#onSettings(settings: Settings) {
		this.settings = settings;
		this.#applyEyeEffects(settings);
		applyAppearance(settings);
		this.#armIdle();
	}

	#onUi(event: UiEvent) {
		switch (event.kind) {
			case "summon":
				if (event.selection) this.selectionChip = event.selection;
				void this.summon();
				break;
			case "hide":
				void this.hide();
				break;
			case "toggle_transcript":
				void this.toggleTranscript();
				break;
			case "ask_selection":
				this.selectionChip = event.text || null;
				void this.summon();
				break;
			case "attach_screenshot":
				this.imageChip = event.image;
				void this.summon();
				break;
			case "drag":
				this.eyes.setDragging(event.over);
				break;
			case "drop":
				void this.#onDrop(event.image, event.paths);
				break;
			case "gaze":
				this.pointer = { x: event.x, y: event.y };
				this.eyes.pointerAt(this.pointer);
				break;
			case "clear":
				void this.clear();
				break;
			case "cycle_thinking":
				void this.cycleThinking();
				break;
			case "action_started":
				this.eyes.touch();
				this.eyes.setActivity("thinking");
				if (event.output === "replace") {
					// Pasted straight back into the app; the bar stays closed (SPEC §6).
					this.#replaceActions.add(event.id);
				} else {
					this.reply = {
						id: event.id,
						kind: event.output === "show" ? "action" : "prompt",
						title: event.name,
						text: "",
						done: false,
						aborted: false,
						tools: [],
						startedAt: Date.now(),
					};
					this.busy = true;
					this.#surface();
					void this.loadTranscript();
				}
				break;
			case "settings_section":
				break;
			case "action_error": {
				// Nothing selected, or the paste failed: then show the result here instead.
				const text = (event.id && this.#replaceResults.get(event.id)) || "";
				if (event.id) {
					this.#replaceActions.delete(event.id);
					this.#replaceResults.delete(event.id);
				}
				this.eyes.error();
				this.reply = {
					id: event.id ?? newId("action-error"),
					kind: "action",
					title: event.name,
					text,
					done: true,
					aborted: false,
					tools: [],
					error: { kind: "action", message: event.message },
				};
				this.busy = false;
				this.#surface();
				this.#armBubble();
				break;
			}
			case "menu":
				if (event.item === "hide_eyes") void this.hide();
				break;
			case "update_ready":
				this.updateReady = event.version;
				break;
			case "layout":
				this.layout = { alignRight: event.alignRight, above: event.above, room: event.room ?? true };
				break;
			case "bring":
				if (event.phase === "start") {
					this.travelling = { dx: event.dx, dy: event.dy };
					this.eyes.travelling();
				} else if (this.travelling) {
					this.travelling = null;
					this.eyes.arrived();
					this.arrived = true;
					setTimeout(() => {
						this.arrived = false;
					}, 700);
				}
				break;
			case "fullscreen":
				this.eyes.setFullscreen(event.active);
				break;
			case "held":
				this.eyes.setHeld(event.active);
				break;
			case "hotkey_hint":
				this.hotkeyHints = event.show;
				break;
		}
	}

	#onHermes(message: HermesEvent) {
		const reply = this.reply;
		switch (message.type) {
			case "status": {
				const was = this.hermes?.state;
				const { type: _type, ...state } = message;
				this.hermes = state;
				if (message.state === "ready") {
					if (was !== "ready") {
						void this.#checkOffer(false);
						void this.loadSlashCatalog();
					}
				} else {
					// Nothing is running any more.
					if (this.busy && message.state === "failed") this.busy = false;
					if (this.eyes.activity === "operating") this.eyes.setActivity("idle");
					this.focusTick += 1;
				}
				break;
			}
			case "learned":
				// Hermes saved something after the turn: a toast and a small nod from the eyes.
				this.eyes.noted();
				this.showToast(`Hermes learned: ${message.text}`);
				break;
			case "model_changed":
				this.threadModel = message.model;
				break;
			case "thinking_changed":
				this.thinkingLevel = message.level;
				this.thinkingLevels = message.levels;
				break;
			case "thinking":
				this.busy = true;
				this.eyes.setActivity("thinking");
				break;
			case "thinking_delta":
				if (reply?.id === message.id) addReasoning(reply, message.delta);
				break;
			case "text_delta":
				if (reply?.id === message.id) {
					reply.text += message.delta;
					foldReasoning(reply);
				}
				this.eyes.setActivity("speaking");
				break;
			case "tool_start":
				if (reply && reply.id !== message.id) break;
				reply?.tools.push({ toolCallId: message.toolCallId, name: message.name, summary: message.summary, ok: null });
				if (reply) foldReasoning(reply);
				this.eyes.step();
				// Hermes using the computer has its own look; every other tool is "thinking".
				this.eyes.setActivity(message.name === "computer_use" ? "operating" : "thinking");
				break;
			case "tool_end": {
				const tool = reply?.tools.find((t) => t.toolCallId === message.toolCallId);
				if (tool) {
					tool.ok = message.ok;
					tool.summary = message.summary || tool.summary;
					if (message.image) tool.image = message.image;
				}
				break;
			}
			case "reply_end":
				// A stale end for another reply never closes the one on screen.
				if (reply && reply.id !== message.id && !reply.done) break;
				if (reply?.id === message.id) {
					reply.text = message.text;
					reply.done = true;
					reply.aborted = message.aborted;
				}
				this.busy = false;
				if (message.aborted) this.eyes.setActivity("idle");
				else if (!reply?.error) {
					// The model's mood tag; without one the fallback rules (a failed tool, then what was said).
					const failed = reply?.tools.some((t) => t.ok === false);
					const fallback = failed ? "sorry" : fallbackLook(this.#lastUserText, message.text);
					this.eyes.replyFinished(asMood(message.mood), saysThanks(this.#lastUserText), Date.now(), fallback);
				}
				void this.loadTranscript();
				this.#armBubble();
				break;
			case "reply_resumed":
				// Hermes's connection restarted while it answered; the answer runs on in Hermes.
				if (reply?.id === message.id) {
					reply.text = message.text;
					reply.done = false;
					reply.aborted = false;
					reply.error = undefined;
					reply.resumed = true;
				} else this.reply = emptyReply(message.id, { text: message.text, resumed: true });
				this.busy = true;
				this.eyes.setActivity("thinking");
				break;
			case "action_delta":
				if (reply?.id === message.id) reply.text += message.delta;
				if (!this.#replaceActions.has(message.id)) this.eyes.setActivity("speaking");
				break;
			case "action_end":
				if (this.#replaceActions.delete(message.id)) {
					// The shell pastes the text; only the eyes react. A failed paste comes as
					// action_error, so keep the text briefly to show it then.
					if (message.aborted) this.eyes.setActivity("idle");
					else {
						this.eyes.replyFinished(asMood(message.mood), false);
						this.#replaceResults.set(message.id, message.text);
						setTimeout(() => this.#replaceResults.delete(message.id), 10_000);
					}
					break;
				}
				if (reply?.id === message.id) {
					reply.text = message.text;
					reply.done = true;
					reply.aborted = message.aborted;
				}
				this.busy = false;
				if (message.aborted) {
					if (!reply?.error) this.eyes.setActivity("idle");
				} else this.eyes.replyFinished(asMood(message.mood), false);
				this.#armBubble();
				break;
			case "context":
				this.contextPercent = message.percent;
				break;
			case "notice":
				// "Remembered: …" and the like: a toast, a small nod from the eyes, and a transcript row.
				this.eyes.noted();
				this.showToast(message.text);
				if (this.mode === "transcript") void this.loadTranscript();
				break;
			case "thread_changed":
				// A new or resumed thread has its own context; Hermes reports it again on its next usage update.
				this.contextPercent = null;
				if (message.reason !== "clear") {
					this.reply = null;
					this.eyes.cleared();
				}
				void this.loadTranscript();
				break;
			case "title":
				break;
			case "settings_changed":
				void this.loadSlashCatalog(true);
				break;
			case "permission": {
				const ask: PermissionAsk = { requestId: message.requestId, title: message.title, detail: message.detail, options: message.options };
				const target = reply && (!message.id || message.id === reply.id) ? reply : null;
				// Nervous until it is answered (docs/EYES.md).
				this.eyes.permissionAsked();
				if (target) target.permissions = [...(target.permissions ?? []), ask];
				else this.reply = emptyReply(message.id ?? newId("ask"), { permissions: [ask] });
				this.#surface();
				break;
			}
			case "permission_closed": {
				const target = this.reply;
				if (!target?.permissions) break;
				const open = target.permissions.find((a) => a.requestId === message.requestId);
				if (open && !open.decided) this.eyes.permissionAnswered();
				target.permissions = target.permissions.filter((a) => a.requestId !== message.requestId);
				break;
			}
			case "error":
				this.eyes.error();
				if (message.errorKind === "auth") void this.#checkOffer(true);
				// A replace action failed: open the bar so the error is seen.
				if (message.id && this.#replaceActions.delete(message.id)) {
					this.reply = {
						id: message.id,
						kind: "action",
						text: "",
						done: true,
						aborted: false,
						tools: [],
						error: { kind: message.errorKind, message: message.message },
					};
					this.#surface();
					this.#armBubble();
					break;
				}
				if (reply && (!message.id || message.id === reply.id)) {
					reply.error = { kind: message.errorKind, message: message.message };
				} else {
					this.reply = emptyReply(message.id ?? newId("err"), { done: true, error: { kind: message.errorKind, message: message.message } });
				}
				this.busy = false;
				this.#surface();
				this.#armBubble();
				break;
			default:
				break;
		}
	}
}
