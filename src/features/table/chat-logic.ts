import type { Event } from "@/bindings/Event";
import type { PlayerId } from "@/bindings/PlayerId";
import type { QuickMessage } from "@/bindings/QuickMessage";
import type { Signal } from "@/bindings/Signal";
import { markForTranslation } from "@/components/language-provider";

/**
 * **Chat and quick message logic** (H5): which messages show in the chat, the
 * one-click quick messages with their key and the priority signals. Who sends
 * what is decided by the engine (`Action::Chat`, `Action::QuickNotice`,
 * `Action::Signal`).
 */

/** The cap on a message's text (that of `table_engine::apply::MAX_CHAT_LENGTH`). */
export const MAX_CHAT = 500;

/** How long a message's speech bubble is shown, in ms. */
export const BUBBLE_MS = 6_000;

/** The one-click quick messages, with their text and key (Alt+1…6). */
export const QUICK_MESSAGES: readonly { kind: QuickMessage; text: string; keyName: string }[] = [
	{ kind: "wait", text: markForTranslation("Wait"), keyName: "Alt+1" },
	{ kind: "responding", text: markForTranslation("I respond"), keyName: "Alt+2" },
	{ kind: "ok", text: markForTranslation("OK"), keyName: "Alt+3" },
	{ kind: "pass", text: markForTranslation("Pass"), keyName: "Alt+4" },
	{ kind: "yourTurn", text: markForTranslation("Your turn"), keyName: "Alt+5" },
	{ kind: "letMeThink", text: markForTranslation("Thinking##let me think"), keyName: "Alt+6" },
];

/**
 * The one-click friendly phrases (v5), to greet, cheer on and say thanks. They
 * go as engine quick messages, not as free text: each player reads them in their
 * own language (`t()`), even if the sender uses another.
 */
export const FRIENDLY_MESSAGES: readonly { kind: QuickMessage; text: string }[] = [
	{ kind: "helloEveryone", text: markForTranslation("Hi everyone!") },
	{ kind: "goodGame", text: markForTranslation("Good game!") },
	{ kind: "nicePlay", text: markForTranslation("Nice play!") },
	{ kind: "greatPlay", text: markForTranslation("What a play!") },
	{ kind: "awesome", text: markForTranslation("That was awesome!") },
	{ kind: "thanks", text: markForTranslation("Thanks!") },
	{ kind: "goodLuck", text: markForTranslation("Good luck!") },
	{ kind: "cheerUp", text: markForTranslation("You've got this!") },
	{ kind: "niceDeck", text: markForTranslation("Awesome deck!") },
	{ kind: "badLuck", text: markForTranslation("Oh, bad luck!") },
	{ kind: "youGotMe", text: markForTranslation("You got me!") },
	{ kind: "sorry", text: markForTranslation("Sorry, my bad!") },
	{ kind: "beRightBack", text: markForTranslation("Be right back") },
	{ kind: "oneMore", text: markForTranslation("One more game?") },
];

/** The priority signals with their text and key (Ctrl+Shift+1…4). */
export const PINGS: readonly { signal: Signal; text: string; shortcut: string; keyName: string }[] =
	[
		{
			signal: "noResponse",
			text: markForTranslation("No response"),
			shortcut: markForTranslation("Signal: no response"),
			keyName: "Ctrl+Shift+1",
		},
		{
			signal: "wait",
			text: markForTranslation("Wait"),
			shortcut: markForTranslation("Signal: wait"),
			keyName: "Ctrl+Shift+2",
		},
		{
			signal: "thinking",
			text: markForTranslation("Thinking"),
			shortcut: markForTranslation("Signal: thinking"),
			keyName: "Ctrl+Shift+3",
		},
		{
			signal: "absent",
			text: markForTranslation("Away"),
			shortcut: markForTranslation("Signal: away"),
			keyName: "Ctrl+Shift+4",
		},
	];

export function quickMessageText(kind: QuickMessage): string {
	return (
		QUICK_MESSAGES.find((a) => a.kind === kind)?.text ??
		FRIENDLY_MESSAGES.find((a) => a.kind === kind)?.text ??
		""
	);
}

/** A chat message or a quick message, as it appears in the list. */
export type ChatMessage = {
	seq: number;
	tMs: number;
	player: PlayerId;
	/** Typed text (`null` in a quick message). */
	text: string | null;
	notice: QuickMessage | null;
};

/** The message an event carries, if it is a chat or quick message one from a player. */
export function eventMessage(ev: Event): ChatMessage | null {
	if (ev.change.type !== "action" || ev.actor.type !== "player") return null;
	const a = ev.change.action;
	const base = { seq: ev.seq, tMs: ev.tMs, player: ev.actor.id };
	if (a.type === "chat") return { ...base, text: a.text, notice: null };
	if (a.type === "quickNotice") return { ...base, text: null, notice: a.kind };
	return null;
}

/** The log's messages, without those of muted players (only for whoever mutes). */
export function chatMessages(log: readonly Event[], muted: readonly PlayerId[]): ChatMessage[] {
	const out = new Set(muted);
	const output: ChatMessage[] = [];
	for (const ev of log) {
		const m = eventMessage(ev);
		if (m && !out.has(m.player)) output.push(m);
	}
	return output;
}

type KeyPress = Pick<KeyboardEvent, "code" | "ctrlKey" | "metaKey" | "shiftKey" | "altKey">;

/**
 * How the key of a quick message or a signal is written: by the physical code
 * (with Shift or Alt, `key` changes symbol). `null` if it is not a digit with
 * Alt or with Ctrl+Shift.
 */
export function communicationKey(e: KeyPress): string | null {
	const d = /^(?:Digit|Numpad)([0-9])$/.exec(e.code)?.[1];
	if (!d) return null;
	const ctrl = e.ctrlKey || e.metaKey;
	if (ctrl && e.shiftKey && !e.altKey) return `Ctrl+Shift+${d}`;
	if (e.altKey && !ctrl && !e.shiftKey) return `Alt+${d}`;
	return null;
}

/** The signal left after choosing `chosen` while at `current`: the same one again removes it. */
export function pingAfterChoosing(current: Signal | null, chosen: Signal): Signal | null {
	return current === chosen ? null : chosen;
}
