// Screenshots of the UI running on the browser mock shell (ui/src/lib/mock.ts): no Tauri,
// no Hermes, no keys. Start the UI first:  bun run ui:dev   (serves http://127.0.0.1:5173)
//
//   bun run screenshots [before|after] [case …]
//   BASE_URL=http://127.0.0.1:5173 bun run screenshots after bar reply
//
// Output: app/.screenshots/<label>/<case>-<viewport>.png
// Odysseus is a desktop app, so the two sizes are a normal and a high-DPI display, not mobile.
import { mkdir } from "node:fs/promises";
import path from "node:path";
import { chromium } from "playwright";

const baseURL = process.env.BASE_URL || "http://127.0.0.1:5173";
const label = process.argv[2] || "after";
const selected = process.argv.slice(3);

const summon = async (page) => {
	await page.getByRole("button", { name: "Open Odysseus" }).click();
	await page.getByRole("textbox", { name: "Message" }).waitFor();
};
/** The Settings window's default size (window.rs). */
const SETTINGS = { width: 860, height: 600 };
/** Picks `option` in the dropdown named `name` (lib/Select.svelte). */
const pick = async (page, name, option) => {
	await page.getByRole("combobox", { name, exact: true }).click();
	await page.getByRole("option", { name: option }).click();
};
const ui = (page, event) => page.evaluate((e) => window.__odysseusMock.ui(e), event);
const action = (page, slot, selection) => page.evaluate(([s, t]) => window.__odysseusMock.action(s, t), [slot, selection]);
const engine = (page, event) => page.evaluate((e) => window.__odysseusMock.hermes(e), event);

const cases = [
	{ name: "pill", path: "/", ready: "role=button[name='Open Odysseus']" },
	{ name: "pill-full-context", path: "/?ctx=0.95&thinking=high", ready: "role=button[name='Open Odysseus']" },
	{ name: "bar", path: "/", ready: "text=23% ctx", prepare: summon },
	{
		name: "reply",
		path: "/",
		ready: "text=Paste it into Paint",
		prepare: async (page) => {
			await summon(page);
			await page.getByRole("textbox", { name: "Message" }).fill("How do I take a screenshot of part of the screen?");
			await page.keyboard.press("Enter");
			await page.getByText("Paste it into Paint").waitFor();
			await page.waitForTimeout(400); // let reply_end land
		},
	},
	{
		name: "reply-low-left",
		path: "/?left&low",
		ready: "text=Paste it into Paint",
		prepare: async (page) => {
			await summon(page);
			await page.getByRole("textbox", { name: "Message" }).fill("How do I take a screenshot of part of the screen?");
			await page.keyboard.press("Enter");
			await page.getByText("Paste it into Paint").waitFor();
			await page.waitForTimeout(400);
		},
	},
	{ name: "bar-large", path: "/?size=large", ready: "text=23% ctx", prepare: summon },
	{
		name: "pill-update",
		path: "/?update=1",
		ready: ".head .dot",
	},
	{
		name: "bar-update",
		path: "/?update=1",
		ready: "text=Restart to update",
		prepare: summon,
	},
	{
		name: "error",
		path: "/",
		ready: "role=alert",
		prepare: async (page) => {
			await summon(page);
			await engine(page, { type: "error", errorKind: "auth", message: "Anthropic rejected the API key (401)." });
		},
	},
	{
		name: "cleared",
		path: "/",
		ready: "text=Context cleared",
		prepare: async (page) => {
			await summon(page);
			await ui(page, { kind: "clear" });
		},
	},
	{
		name: "chips",
		path: "/",
		ready: "role=button[name='Remove selection']",
		prepare: async (page) => {
			await ui(page, { kind: "ask_selection", text: "Thanks for the quick turnaround, I'll loop in Sam." });
		},
	},
	{
		// A short message: the meter and thinking level stay in the bar until it reaches them.
		name: "typing-short",
		path: "/",
		ready: "role=button[name='Remove selection']",
		prepare: async (page) => {
			await ui(page, { kind: "ask_selection", text: "Thanks for the quick turnaround, I'll loop in Sam." });
			await page.getByRole("textbox", { name: "Message" }).fill("Warmer");
			await page.waitForTimeout(300);
		},
	},
	{
		// Typing past them: the meter and thinking level float into the strip above the bar.
		name: "typing",
		path: "/",
		ready: "role=button[name='Remove selection']",
		prepare: async (page) => {
			await ui(page, { kind: "ask_selection", text: "Thanks for the quick turnaround, I'll loop in Sam." });
			await page.getByRole("textbox", { name: "Message" }).fill("Make this sound warmer but keep it short");
			await page.waitForTimeout(300);
		},
	},
	{
		// Both attachments while typing: the busiest the row gets.
		name: "typing-both",
		path: "/",
		ready: "role=button[name='Remove screenshot']",
		prepare: async (page) => {
			// A stand-in capture: a window with a title bar and a few lines.
			const data = await page.evaluate(() => {
				const c = document.createElement("canvas");
				c.width = 320;
				c.height = 200;
				const g = c.getContext("2d");
				g.fillStyle = "#e9edf3";
				g.fillRect(0, 0, 320, 200);
				g.fillStyle = "#3b6ea8";
				g.fillRect(0, 0, 320, 26);
				g.fillStyle = "#9aa6b8";
				for (let y = 48; y < 180; y += 22) g.fillRect(24, y, 120 + ((y * 7) % 150), 8);
				return c.toDataURL("image/png").split(",")[1];
			});
			await ui(page, { kind: "attach_screenshot", image: { data, mimeType: "image/png" } });
			await ui(page, { kind: "ask_selection", text: "Thanks for the quick turnaround, I'll loop in Sam." });
			await page.getByRole("textbox", { name: "Message" }).fill("Does this match the screenshot?");
			await page.waitForTimeout(300);
		},
	},
	{
		// Low on the screen the strip is under the bar.
		name: "typing-low",
		path: "/?low",
		ready: "role=button[name='Remove selection']",
		prepare: async (page) => {
			await ui(page, { kind: "ask_selection", text: "Thanks for the quick turnaround, I'll loop in Sam." });
			await page.getByRole("textbox", { name: "Message" }).fill("Make this sound warmer but keep it short");
			await page.waitForTimeout(300);
		},
	},
	{
		// Against the top of the screen: one pill beside the attachment instead.
		name: "typing-noroom",
		path: "/?noroom",
		ready: "role=button[name='Remove selection']",
		prepare: async (page) => {
			await ui(page, { kind: "ask_selection", text: "Thanks for the quick turnaround, I'll loop in Sam." });
			await page.getByRole("textbox", { name: "Message" }).fill("Make this sound warmer but keep it short");
			await page.waitForTimeout(300);
		},
	},
	{
		// Both attachments, against the top of the screen: the busiest the row gets.
		name: "typing-both-noroom",
		path: "/?noroom",
		ready: "role=button[name='Remove screenshot']",
		prepare: async (page) => {
			// A stand-in capture: a window with a title bar and a few lines.
			const data = await page.evaluate(() => {
				const c = document.createElement("canvas");
				c.width = 320;
				c.height = 200;
				const g = c.getContext("2d");
				g.fillStyle = "#e9edf3";
				g.fillRect(0, 0, 320, 200);
				g.fillStyle = "#3b6ea8";
				g.fillRect(0, 0, 320, 26);
				g.fillStyle = "#9aa6b8";
				for (let y = 48; y < 180; y += 22) g.fillRect(24, y, 120 + ((y * 7) % 150), 8);
				return c.toDataURL("image/png").split(",")[1];
			});
			await ui(page, { kind: "attach_screenshot", image: { data, mimeType: "image/png" } });
			await ui(page, { kind: "ask_selection", text: "Thanks for the quick turnaround, I'll loop in Sam." });
			await page.getByRole("textbox", { name: "Message" }).fill("Does this match the screenshot?");
			await page.waitForTimeout(300);
		},
	},
	{
		name: "chip-screenshot",
		path: "/",
		ready: "role=button[name='Remove screenshot']",
		prepare: async (page) => {
			// A stand-in capture: a window with a title bar and a few lines.
			const data = await page.evaluate(() => {
				const c = document.createElement("canvas");
				c.width = 320;
				c.height = 200;
				const g = c.getContext("2d");
				g.fillStyle = "#e9edf3";
				g.fillRect(0, 0, 320, 200);
				g.fillStyle = "#3b6ea8";
				g.fillRect(0, 0, 320, 26);
				g.fillStyle = "#9aa6b8";
				for (let y = 48; y < 180; y += 22) g.fillRect(24, y, 120 + ((y * 7) % 150), 8);
				return c.toDataURL("image/png").split(",")[1];
			});
			await ui(page, { kind: "attach_screenshot", image: { data, mimeType: "image/png" } });
		},
	},
	{
		name: "input-long",
		path: "/",
		ready: "role=textbox[name='Message']",
		prepare: async (page) => {
			await summon(page);
			const box = page.getByRole("textbox", { name: "Message" });
			await box.fill(
				"Can you look at the report I have open and tell me which of the three regions grew fastest last quarter, then draft a short note to Sam about it? Keep the note friendly, mention the numbers, and say I can talk it through on Thursday if that is easier. Also check whether the totals in the last table add up, I think one of them is off by a little.",
			);
			await box.dispatchEvent("input");
		},
	},
	{
		// Scrolled back over the reply bubble: the conversation before it, fading at the edge.
		name: "reply-history",
		path: "/",
		ready: "text=Paste it into Paint",
		prepare: async (page) => {
			await summon(page);
			await page.getByRole("textbox", { name: "Message" }).fill("How do I take a screenshot of part of the screen?");
			await page.keyboard.press("Enter");
			await page.getByText("Paste it into Paint").waitFor();
			await page.waitForTimeout(400);
			await page.getByText("Paste it into Paint").hover();
			await page.mouse.wheel(0, -90);
			await page.waitForTimeout(500);
		},
	},
	{
		name: "transcript",
		path: "/",
		ready: "text=Earlier conversation summarized",
		prepare: async (page) => {
			await summon(page);
			await page.keyboard.press("Control+j");
		},
	},
	{
		name: "action-show",
		path: "/",
		ready: "text=the second flip undoes the first",
		prepare: async (page) => {
			await action(page, 4);
			await page.getByText("the second flip undoes the first").waitFor();
			await page.waitForTimeout(300); // let action_end land
		},
	},
	{
		name: "action-no-selection",
		path: "/",
		ready: "text=Select some text first",
		prepare: (page) => action(page, 2, ""),
	},
	{
		name: "hotkey-hints",
		path: "/",
		ready: "role=status[name='Ctrl+Alt keys']",
		prepare: async (page) => {
			await page.getByRole("button", { name: "Open Odysseus" }).waitFor();
			await ui(page, { kind: "hotkey_hint", show: true });
		},
	},
	{
		name: "hotkey-hints-left-low",
		path: "/?left&low",
		ready: "role=status[name='Ctrl+Alt keys']",
		prepare: async (page) => {
			await page.getByRole("button", { name: "Open Odysseus" }).waitFor();
			await ui(page, { kind: "hotkey_hint", show: true });
		},
	},
	{
		name: "hotkey-hints-transcript",
		path: "/",
		ready: "role=status[name='Ctrl+Alt keys']",
		prepare: async (page) => {
			await summon(page);
			await page.keyboard.press("Control+j");
			await page.getByText("Earlier conversation summarized").waitFor();
			await ui(page, { kind: "hotkey_hint", show: true });
		},
	},
	{
		name: "hotkey-hints-reply",
		path: "/?left&low",
		ready: "role=status[name='Ctrl+Alt keys']",
		prepare: async (page) => {
			await summon(page);
			await page.getByRole("textbox", { name: "Message" }).fill("How do I take a screenshot of part of the screen?");
			await page.keyboard.press("Enter");
			await page.getByText("Paste it into Paint").waitFor();
			await page.waitForTimeout(400);
			await ui(page, { kind: "hotkey_hint", show: true });
		},
	},
	{ name: "hermes-missing", path: "/?hermes=missing", ready: "text=Odysseus needs Hermes Agent.", prepare: summon },
	{ name: "hermes-first-start", path: "/?hermes=first", ready: "text=Setting up Hermes for the first time", prepare: summon },
	{ name: "hermes-failed", path: "/?hermes=failed", ready: "text=Try again", prepare: summon },
	{ name: "hermes-offer", path: "/?offer=1", ready: "text=Use the model and keys from your own Hermes?", prepare: summon },
	{
		name: "permission",
		path: "/?ask=1",
		ready: "text=Allow for this session",
		prepare: async (page) => {
			await summon(page);
			await page.getByRole("textbox", { name: "Message" }).fill("Clean up the temp files in my Downloads folder");
			await page.keyboard.press("Enter");
			await page.getByText("Allow for this session").waitFor();
		},
	},
	{
		name: "settings-app",
		path: "/settings.html?update=1#app",
		size: SETTINGS,
		ready: "text=installs when you quit or restart",
	},
	{ name: "settings-appearance", path: "/settings.html#appearance", size: SETTINGS, ready: "role=heading[name='Appearance']" },
	{
		name: "settings-appearance-look",
		path: "/settings.html?hair=swept&brows=natural#appearance",
		size: SETTINGS,
		ready: "role=heading[name='Appearance']",
		prepare: async (page) => {
			// The Look heading at the top, with the preview under it.
			await page.getByRole("img", { name: /^Preview of/ }).first().waitFor();
			await page.evaluate(() => [...document.querySelectorAll("h3")].find((h) => h.textContent === "Look")?.scrollIntoView({ block: "start" }));
		},
	},
	{ name: "settings-appearance-narrow", path: "/settings.html#appearance", size: { width: 520, height: 600 }, ready: "role=heading[name='Appearance']" },
	{
		name: "settings-actions",
		path: "/settings.html#actions",
		size: SETTINGS,
		ready: "role=textbox[name='Action 5 prompt']",
		prepare: async (page) => {
			await page.getByRole("textbox", { name: "Action 2 prompt" }).fill("Fix spelling and grammar. Keep British spelling.");
		},
	},
	// A maximised window, and the narrow one: the list must not stretch or overflow.
	{ name: "settings-actions-wide", path: "/settings.html#actions", size: { width: 1700, height: 990 }, ready: "role=textbox[name='Action 5 prompt']" },
	{ name: "settings-actions-narrow", path: "/settings.html#actions", size: { width: 520, height: 600 }, ready: "role=textbox[name='Action 5 prompt']" },
	{ name: "settings", path: "/settings.html", size: SETTINGS, ready: "role=heading[name='Actions']" },
	{
		name: "settings-keys-warnings",
		path: "/settings.html?altgr=1&taken=action2#keys",
		size: SETTINGS,
		ready: "text=Use Ctrl+Shift instead",
	},
	{
		name: "history",
		path: "/history.html",
		size: { width: 760, height: 560 },
		ready: "role=button[name='Restore as current']",
		prepare: async (page) => {
			await page.getByText("Draft a polite reply").click();
			await page.getByText("Quality 82 keeps text sharp", { exact: false }).waitFor();
		},
	},
];

// Stress fixtures use the public mock hooks and URL options, just like the original cases.
for (const [id, heading] of Object.entries({
	actions: "Actions",
	keys: "Keys",
	appearance: "Appearance",
	hermes: "Hermes",
	app: "App",
})) {
	cases.push({
		name: `settings-real-${heading.toLowerCase().replaceAll(" ", "-")}`,
		path: `/settings.html?altgr=1&taken=action2#${id}`,
		size: SETTINGS,
		ready: `role=heading[name='${heading}']`,
	});
}
cases.push(
	{ name: "history-empty", path: "/history.html?empty=1", size: { width: 760, height: 560 }, ready: "text=No history yet." },
	{ name: "history-many", path: "/history.html?many=1&long=1", size: { width: 760, height: 560 }, ready: "text=Archive 1:" },
	{
		name: "history-no-results",
		path: "/history.html",
		size: { width: 760, height: 560 },
		ready: "text=No matches.",
		prepare: async (page) => {
			await page.getByRole("searchbox").fill("no-such-conversation");
		},
	},
	{
		name: "transcript-long",
		path: "/?long=1",
		ready: "text=Files ready for review",
		prepare: async (page) => {
			await summon(page);
			await page.keyboard.press("Control+j");
		},
	},
	{
		name: "reply-long-tools",
		path: "/",
		ready: "text=Review complete",
		prepare: async (page) => {
			await summon(page);
			await page.getByRole("textbox", { name: "Message" }).fill("Review these files");
			await page.keyboard.press("Enter");
			await page.waitForTimeout(3500);
			await ui(page, { kind: "action_started", id: "stress", slot: 4, name: "Review files", output: "show" });
			for (let i = 0; i < 12; i++) {
				await engine(page, {
					type: "tool_start",
					id: "stress",
					toolCallId: `stress-${i}`,
					name: "read",
					summary: `C:\\Projects\\${"LongDirectory".repeat(12)}\\file-${i}.md`,
				});
				await engine(page, {
					type: "tool_end",
					id: "stress",
					toolCallId: `stress-${i}`,
					ok: i !== 5,
					summary: `C:\\Projects\\${"LongDirectory".repeat(12)}\\file-${i}.md`,
				});
			}
			await engine(page, { type: "action_delta", id: "stress", delta: "Review complete. " + "Unbroken".repeat(45) });
		},
	},
	{
		name: "error-long",
		path: "/",
		ready: "role=alert",
		prepare: async (page) => {
			await summon(page);
			await engine(page, {
				type: "error",
				errorKind: "auth",
				message: "Connection failed for https://example.com/" + "endpoint".repeat(35),
			});
		},
	},
	{
		name: "focus-message",
		path: "/",
		ready: "textarea:focus-visible",
		prepare: async (page) => {
			await summon(page);
			await page.keyboard.press("Tab");
			await page.keyboard.press("Shift+Tab");
		},
	},
	{
		name: "focus-settings",
		path: "/settings.html",
		size: SETTINGS,
		ready: ":focus-visible",
		prepare: async (page) => {
			await page.getByRole("heading", { name: "Actions", exact: true }).waitFor();
			await page.keyboard.press("Tab");
			await page.keyboard.press("Tab");
		},
	},
	{
		name: "focus-pill",
		path: "/",
		ready: ".head .eyes:focus-visible",
		prepare: async (page) => {
			await page.keyboard.press("Tab");
		},
	},
);

cases.push(
	{
		name: "streaming",
		path: "/",
		ready: ".current .md",
		prepare: async (page) => {
			await summon(page);
			await page.clock.install();
			await page.getByRole("textbox", { name: "Message" }).fill("How do I take a screenshot?");
			await page.keyboard.press("Enter");
			await page.clock.runFor(1300);
		},
	},
);

const viewports = [
	{ name: "desktop", width: 1280, height: 800, deviceScaleFactor: 1 },
	{ name: "hidpi", width: 1280, height: 800, deviceScaleFactor: 2 },
];

if (!/^[a-zA-Z0-9_-]+$/.test(label)) throw new Error("Use a simple capture label, e.g. before or after.");
for (const name of selected) {
	if (!cases.some((c) => c.name === name)) throw new Error(`Unknown case: ${name}. Known: ${cases.map((c) => c.name).join(", ")}`);
}
const targets = cases.filter((c) => selected.length === 0 || selected.includes(c.name));
const out = path.resolve(import.meta.dirname, "..", ".screenshots", label);
await mkdir(out, { recursive: true });

const browser = await chromium.launch({ headless: true, ...(process.env.CHROME ? { executablePath: process.env.CHROME } : {}) });
try {
	for (const item of targets) {
		for (const vp of viewports) {
			const context = await browser.newContext({
				viewport: item.size ?? { width: vp.width, height: vp.height },
				deviceScaleFactor: vp.deviceScaleFactor,
				colorScheme: "dark",
				reducedMotion: "reduce",
				locale: "en-US",
				timezoneId: "UTC",
			});
			try {
				context.setDefaultTimeout(15000);
				const page = await context.newPage();
				const response = await page.goto(new URL(item.path, baseURL).href, { waitUntil: "domcontentloaded" });
				if (!response?.ok()) throw new Error(`${item.name}: HTTP ${response?.status() ?? "no response"}`);
				await page.getByRole("button", { name: "Open Odysseus" }).or(page.locator("main")).first().waitFor();
				if (item.prepare) await item.prepare(page);
				await page.locator(item.ready).first().waitFor({ state: "visible" });
				await page.evaluate(() => document.fonts.ready);
				const file = path.join(out, `${item.name}-${vp.name}.png`);
				// Clip to what the window draws (pill or bar, bubble) plus a margin of stand-in desktop.
				const box = item.size
					? null
					: await page.evaluate(() => {
							const rects = [...document.querySelectorAll(".head, .strip, .bubbles, .hint-bubble, .window")].map((el) => el.getBoundingClientRect());
							if (rects.length === 0) return null;
							const x = Math.min(...rects.map((r) => r.left));
							const y = Math.min(...rects.map((r) => r.top));
							return { x, y, width: Math.max(...rects.map((r) => r.right)) - x, height: Math.max(...rects.map((r) => r.bottom)) - y };
						});
				const m = 40;
				const clip = box && {
					x: Math.max(0, box.x - m),
					y: Math.max(0, box.y - m),
					width: Math.min(vp.width, box.width + 2 * m),
					height: Math.min(vp.height, box.height + 2 * m),
				};
				await page.screenshot({
					path: file,
					animations: "disabled",
					caret: "hide",
					fullPage: Boolean(item.fullPage),
					...(clip ? { clip } : {}),
				});
				console.log(file);
			} finally {
				await context.close();
			}
		}
	}
} finally {
	await browser.close();
}
