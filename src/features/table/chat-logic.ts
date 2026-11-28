import type { Event } from "@/bindings/Event";
import type { PlayerId } from "@/bindings/PlayerId";
import type { QuickMessage } from "@/bindings/QuickMessage";
import type { Signal } from "@/bindings/Signal";
import { markForTranslation } from "@/components/language-provider";

/**
 * **Cuentas del chat y los avisos** (H5): qué mensajes salen en el chat, los
 * avisos de un clic con su tecla y las señales de prioridad. Quién manda qué
 * lo decide el motor (`Accion::Chat`, `Accion::Aviso`, `Accion::Senal`).
 */

/** El tope del texto de un mensaje (el de `mesa::aplicar::MAX_CHAT`). */
export const MAX_CHAT = 500;

/** Cuánto se enseña el bocadillo de un mensaje, en ms. */
export const BUBBLE_MS = 6_000;

/** Los avisos de un clic, con su texto y su tecla (Alt+1…6). */
export const QUICK_MESSAGES: readonly { tipo: QuickMessage; texto: string; tecla: string }[] = [
	{ tipo: "espera", texto: markForTranslation("Wait"), tecla: "Alt+1" },
	{ tipo: "respondo", texto: markForTranslation("I respond"), tecla: "Alt+2" },
	{ tipo: "ok", texto: markForTranslation("OK"), tecla: "Alt+3" },
	{ tipo: "paso", texto: markForTranslation("Pass"), tecla: "Alt+4" },
	{ tipo: "tuTurno", texto: markForTranslation("Your turn"), tecla: "Alt+5" },
	{ tipo: "pienso", texto: markForTranslation("Thinking##let me think"), tecla: "Alt+6" },
];

/**
 * Las frases amigables de un clic (v5), para saludar, animar y dar las gracias.
 * Van como avisos del motor, no como texto libre: cada jugador las lee en su
 * idioma (`t()`), aunque quien las mande use otro.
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

/** Las señales de prioridad con su texto y su tecla (Ctrl+Mayús+1…4). */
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

/** Un mensaje del chat o un aviso, tal como sale en la lista. */
export type ChatMessage = {
	seq: number;
	tMs: number;
	jugador: PlayerId;
	/** Texto escrito (`null` en un aviso). */
	texto: string | null;
	aviso: QuickMessage | null;
};

/** El mensaje que lleva un evento, si es de chat o de aviso y de un jugador. */
export function eventMessage(ev: Event): ChatMessage | null {
	if (ev.cambio.tipo !== "accion" || ev.actor.tipo !== "jugador") return null;
	const a = ev.cambio.accion;
	const base = { seq: ev.seq, tMs: ev.tMs, jugador: ev.actor.id };
	if (a.que === "chat") return { ...base, texto: a.texto, aviso: null };
	if (a.que === "aviso") return { ...base, texto: null, aviso: a.tipo };
	return null;
}

/** Los mensajes del registro, sin los de los jugadores silenciados (solo para quien silencia). */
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
 * Cómo se escribe la tecla de un aviso o una señal: por el código físico
 * (con Mayús o Alt, `key` cambia de símbolo). `null` si no es un dígito con
 * Alt o con Ctrl+Mayús.
 */
export function communicationKey(e: KeyPress): string | null {
	const d = /^(?:Digit|Numpad)([0-9])$/.exec(e.code)?.[1];
	if (!d) return null;
	const ctrl = e.ctrlKey || e.metaKey;
	if (ctrl && e.shiftKey && !e.altKey) return `Ctrl+Mayús+${d}`;
	if (e.altKey && !ctrl && !e.shiftKey) return `Alt+${d}`;
	return null;
}

/** La señal que queda al elegir `elegida` estando `actual`: la misma otra vez la quita. */
export function pingAfterChoosing(current: Signal | null, chosen: Signal): Signal | null {
	return current === chosen ? null : chosen;
}
