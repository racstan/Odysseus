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
A wakeup the assistant scheduled because the user asked it to, such as a timer or a repeating check.
_Avoid_: Job (in user-facing text), cron, reminder (a reminder is one kind of task)

## Hermes

**Hermes home**:
The Hermes Agent data folder Odysseus uses (its `config.yaml`, sessions, skills and add-ons), kept apart from any Hermes setup the user has of their own.
_Avoid_: Profile, data dir (in user-facing text), Hermes config (that is one file inside it)
