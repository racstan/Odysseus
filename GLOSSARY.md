# Odysseus

A desktop assistant that lives as a pair of eyes at the edge of the screen, with Hermes Agent behind it. These are the words its docs, code and UI use for things specific to it.

## Surfaces

**Eyes**:
Odysseus at rest: the small dark shape with two eyes that sits at the edge of the screen and shows what Odysseus is doing.
_Avoid_: Pill (in user-facing text; it is only the name of the shape), widget, mascot, avatar

**Bar**:
The eyes opened up into a text box for typing a message.
_Avoid_: Input, prompt box, chat box

**Bubble**:
The translucent box under or over the bar where a reply appears.
_Avoid_: Popup, panel, card

**Wide**:
The bar and bubble at their larger width, for reading back through the thread.
_Avoid_: Expanded, full width, open (the bar is open whenever it shows, at any width)

**Transcript**:
The whole thread shown at once, opened with `Ctrl+J`.
_Avoid_: History (History is where cleared threads and past actions are kept), log

## Conversation

**Thread**:
The one running conversation with the assistant, kept until the user clears it. One thread is one Hermes session.
_Avoid_: Chat, session (in user-facing text; Hermes's word for what a thread is stored as)

**Steer**:
A message sent while a reply is running, which the assistant takes in at its next step instead of after the reply ends.
_Avoid_: Interrupt, queue, follow-up

## Scheduled tasks

**Task**:
Something the assistant does on a schedule because the user asked it to, such as a reminder or a daily check. Hermes keeps and runs them (its cron jobs) while Odysseus is running.
_Avoid_: Job (in user-facing text), cron, reminder (a reminder is one kind of task)

**Permission prompt**:
Hermes asking, in the bubble, before it runs something risky, with its own choices (allow once, for this thread, always, deny).
_Avoid_: Approval dialog, confirmation

**Action**:
A selection hotkey (Rewrite, Fix grammar, …) that sends the selected text with a fixed instruction and pastes back or shows the result.
_Avoid_: Command, macro

## Hermes

**Hermes**:
Hermes Agent, the separately installed program that is the whole backend: models, keys, tools, memory, skills and tasks. Odysseus starts it and shows what it does.
_Avoid_: Engine, server, backend (in user-facing text)

**Add-on**:
Something that gives Hermes more to work with: a Hermes plugin, skill, MCP server or toolset. Settings > Add-ons lists them; Hermes installs and runs them.
_Avoid_: Extension, integration, module

**Computer use**:
Hermes looking at the screen and clicking and typing in the user's apps, through its own `computer_use` toolset and driver (cua-driver). Odysseus only switches it on and shows it.
_Avoid_: Desktop control, automation, computer control

**Hermes home**:
The Hermes Agent data folder Odysseus uses (its `config.yaml`, sessions, skills and add-ons), kept apart from any Hermes setup the user has of their own.
_Avoid_: Profile, data dir (in user-facing text), Hermes config (that is one file inside it)

**Hermes status**:
Where Odysseus is with Hermes, shown in the bar when it is not ready: not installed, starting (setting up the first time), or stopped and retrying.
_Avoid_: Connection, engine status
