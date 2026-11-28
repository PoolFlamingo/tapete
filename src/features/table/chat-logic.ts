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

/** The cap on a message's text (that of `mesa::apply::MAX_CHAT_LENGTH`). */
export const MAX_CHAT = 500;

/** How long a message's speech bubble is shown, in ms. */
export const BUBBLE_MS = 6_000;

/** The one-click quick messages, with their text and key (Alt+1…6). */
export const QUICK_MESSAGES: readonly { tipo: QuickMessage; texto: string; tecla: string }[] = [
	{ tipo: "espera", texto: markForTranslation("Wait"), tecla: "Alt+1" },
	{ tipo: "respondo", texto: markForTranslation("I respond"), tecla: "Alt+2" },
	{ tipo: "ok", texto: markForTranslation("OK"), tecla: "Alt+3" },
	{ tipo: "paso", texto: markForTranslation("Pass"), tecla: "Alt+4" },
	{ tipo: "tuTurno", texto: markForTranslation("Your turn"), tecla: "Alt+5" },
	{ tipo: "pienso", texto: markForTranslation("Thinking##let me think"), tecla: "Alt+6" },
];

/**
 * The one-click friendly phrases (v5), to greet, cheer on and say thanks. They
 * go as engine quick messages, not as free text: each player reads them in their
 * own language (`t()`), even if the sender uses another.
 */
export const FRIENDLY_MESSAGES: readonly { tipo: QuickMessage; texto: string }[] = [
	{ tipo: "holaATodos", texto: markForTranslation("Hi everyone!") },
	{ tipo: "buenaPartida", texto: markForTranslation("Good game!") },
	{ tipo: "buenaJugada", texto: markForTranslation("Nice play!") },
	{ tipo: "jugadon", texto: markForTranslation("What a play!") },
	{ tipo: "quePasada", texto: markForTranslation("That was awesome!") },
	{ tipo: "gracias", texto: markForTranslation("Thanks!") },
	{ tipo: "suerte", texto: markForTranslation("Good luck!") },
	{ tipo: "animo", texto: markForTranslation("You've got this!") },
	{ tipo: "buenMazo", texto: markForTranslation("Awesome deck!") },
	{ tipo: "malaSuerte", texto: markForTranslation("Oh, bad luck!") },
	{ tipo: "meHasPillado", texto: markForTranslation("You got me!") },
	{ tipo: "perdon", texto: markForTranslation("Sorry, my bad!") },
	{ tipo: "vuelvoEnseguida", texto: markForTranslation("Be right back") },
	{ tipo: "otraMas", texto: markForTranslation("One more game?") },
];

/** The priority signals with their text and key (Ctrl+Shift+1…4). */
export const PINGS: readonly { senal: Signal; texto: string; atajo: string; tecla: string }[] = [
	{
		senal: "sinRespuesta",
		texto: markForTranslation("No response"),
		atajo: markForTranslation("Signal: no response"),
		tecla: "Ctrl+Mayús+1",
	},
	{
		senal: "espera",
		texto: markForTranslation("Wait"),
		atajo: markForTranslation("Signal: wait"),
		tecla: "Ctrl+Mayús+2",
	},
	{
		senal: "pensando",
		texto: markForTranslation("Thinking"),
		atajo: markForTranslation("Signal: thinking"),
		tecla: "Ctrl+Mayús+3",
	},
	{
		senal: "ausente",
		texto: markForTranslation("Away"),
		atajo: markForTranslation("Signal: away"),
		tecla: "Ctrl+Mayús+4",
	},
];

export function quickMessageText(kind: QuickMessage): string {
	return (
		QUICK_MESSAGES.find((a) => a.tipo === kind)?.texto ??
		FRIENDLY_MESSAGES.find((a) => a.tipo === kind)?.texto ??
		""
	);
}

/** A chat message or a quick message, as it appears in the list. */
export type ChatMessage = {
	seq: number;
	tMs: number;
	jugador: PlayerId;
	/** Typed text (`null` in a quick message). */
	texto: string | null;
	aviso: QuickMessage | null;
};

/** The message an event carries, if it is a chat or quick message one from a player. */
export function eventMessage(ev: Event): ChatMessage | null {
	if (ev.cambio.tipo !== "accion" || ev.actor.tipo !== "jugador") return null;
	const a = ev.cambio.accion;
	const base = { seq: ev.seq, tMs: ev.tMs, jugador: ev.actor.id };
	if (a.que === "chat") return { ...base, texto: a.texto, aviso: null };
	if (a.que === "aviso") return { ...base, texto: null, aviso: a.tipo };
	return null;
}

/** The log's messages, without those of muted players (only for whoever mutes). */
export function chatMessages(log: readonly Event[], muted: readonly PlayerId[]): ChatMessage[] {
	const out = new Set(muted);
	const output: ChatMessage[] = [];
	for (const ev of log) {
		const m = eventMessage(ev);
		if (m && !out.has(m.jugador)) output.push(m);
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
	if (ctrl && e.shiftKey && !e.altKey) return `Ctrl+Mayús+${d}`;
	if (e.altKey && !ctrl && !e.shiftKey) return `Alt+${d}`;
	return null;
}

/** The signal left after choosing `chosen` while at `current`: the same one again removes it. */
export function pingAfterChoosing(current: Signal | null, chosen: Signal): Signal | null {
	return current === chosen ? null : chosen;
}
