import type { AppError } from "@/bindings/AppError";
import type { DecisionPasar } from "@/bindings/DecisionPasar";
import type { EleccionPasar } from "@/bindings/EleccionPasar";
import type { ModoPaquete } from "@/bindings/ModoPaquete";
import type { Newer } from "@/bindings/Newer";
import type { PackageInfo } from "@/bindings/PackageInfo";
import type { ProgresoPasar } from "@/bindings/ProgresoPasar";
import type { ReceiverState } from "@/bindings/ReceiverState";
import type { ResolucionPasar } from "@/bindings/ResolucionPasar";
import type { ReviewedDeck } from "@/bindings/ReviewedDeck";
import type { SenderState } from "@/bindings/SenderState";
import { markForTranslation } from "@/components/language-provider";

/**
 * The pure logic of the deck transfer screens (without React or Rust): what the person chooses for
 * each deck in the offer and what is needed to be able to go on. The screen only paints this; it is
 * decided here.
 */

/** What the person has chosen for a deck of the offer. */
export type Choice = {
	eleccion: EleccionPasar;
	/** Only counts if the deck already exists here and “No” has not been said. */
	resolucion: ResolucionPasar | null;
};

/** When the offer arrives: everything “with proxies” (or the deck as is) and nothing resolved. */
export function initialChoices(offer: ReviewedDeck[]): Choice[] {
	return offer.map(() => ({ eleccion: "conProxies", resolucion: null }));
}

/** The accepted decks that already exist here and do not yet say what to do. */
export function unresolvedConflicts(offer: ReviewedDeck[], chosen: Choice[]): number[] {
	return offer
		.map((d, i) => (d.conflicto && chosen[i]?.eleccion !== "no" && !chosen[i]?.resolucion ? i : -1))
		.filter((i) => i >= 0);
}

/** Is at least one deck accepted? */
export function anythingLeft(chosen: Choice[]): boolean {
	return chosen.some((e) => e.eleccion !== "no");
}

/** The answer can be sent: something accepted and nothing left to resolve. */
export function canRespond(offer: ReviewedDeck[], chosen: Choice[]): boolean {
	return chosen.length === offer.length && unresolvedConflicts(offer, chosen).length === 0;
}

/** What is sent to Rust. */
export function toDecisions(offer: ReviewedDeck[], chosen: Choice[]): DecisionPasar[] {
	return offer.map((d, i) => {
		const e = chosen[i] ?? { eleccion: "no" as const, resolucion: null };
		return {
			indice: i,
			eleccion: e.eleccion,
			resolucion: d.conflicto && e.eleccion !== "no" ? e.resolucion : null,
		};
	});
}

/** The decks here that are going to be replaced (their ids). */
export function replacedDecks(offer: ReviewedDeck[], chosen: Choice[]): string[] {
	return offer.flatMap((d, i) => {
		const e = chosen[i];
		return d.conflicto && e && e.eleccion !== "no" && e.resolucion === "reemplazar"
			? [d.conflicto.deckId]
			: [];
	});
}

/** “Original cards only” only makes sense if the deck has proxies. */
export function optionsFor(d: ReviewedDeck): EleccionPasar[] {
	return d.deck.proxies ? ["conProxies", "soloOriginales", "no"] : ["conProxies", "no"];
}

/** Which of the two copies is more recent, for the “you already have it” notice. */
export function whichIsNewer(m: Newer): "aqui" | "llega" | "igual" | "desconocido" {
	return m;
}

/** What something weighs, in a short phrase (`1,2 MB`, `340 KB`). */
export function formatBytes(bytes: number, locale = "es"): string {
	const n = (v: number, dec: number) =>
		new Intl.NumberFormat(locale, { maximumFractionDigits: dec }).format(v);
	if (bytes < 1024) return `${n(bytes, 0)} B`;
	if (bytes < 1024 * 1024) return `${n(bytes / 1024, 0)} KB`;
	if (bytes < 1024 * 1024 * 1024)
		return `${n(bytes / 1024 / 1024, bytes < 10 * 1024 * 1024 ? 1 : 0)} MB`;
	return `${n(bytes / 1024 / 1024 / 1024, 1)} GB`;
}

/** What a package weighs in this mode. */
export function packageSize(i: PackageInfo | undefined, mode: ModoPaquete): number {
	if (!i) return 0;
	return mode === "optimizado"
		? i.tamanoOptimizado
		: mode === "original"
			? i.tamano
			: i.tamanoOriginales;
}

/** The 8-digit code in two groups of four (`1234 5678`). */
export function formatDigits(c: string): string {
	return c.length === 8 ? `${c.slice(0, 4)} ${c.slice(4)}` : c;
}

/** What is left before the code expires, like `4:32` (never negative). */
export function countdown(expiresMs: number, nowMs: number): string {
	const s = Math.max(0, Math.ceil((expiresMs - nowMs) / 1000));
	return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** How far along (0–100) the deck being moved is, adding those already finished. */
export function percent(p: ProgresoPasar | null): number {
	if (!p || p.decksTotal === 0) return 0;
	const deck = p.total > 0 ? p.hechos / p.total : 0;
	return Math.min(100, Math.round(((p.decksHechos + deck) / p.decksTotal) * 100));
}

/** There is an exchange in progress that closing the screen would cancel. */
export function isReceiverBusy(e: ReceiverState | null): boolean {
	return !!e && ["peticion", "conectado", "oferta", "recibiendo"].includes(e.fase);
}

export function isReceiverDone(e: ReceiverState | null): boolean {
	return !!e && ["terminado", "cancelado", "caducado", "error"].includes(e.fase);
}

export function isSenderBusy(e: SenderState | null): boolean {
	return !!e && !["terminado", "cancelado", "error"].includes(e.fase);
}

/** The texts for what can go wrong. The Rust data only carries the `motivo`. */
const REASONS: Record<string, string> = {
	codigo_de_partida: markForTranslation(
		"That is the code of a game (it starts with PB1-). Here you need the one from “Receive a deck” (it starts with PBD1-).",
	),
	codigo_de_deck: markForTranslation(
		"That is the code from “Receive a deck” (it starts with PBD1-), not a game code.",
	),
	codigo: markForTranslation("That code isn't valid: copy all of it; it starts with PBD1-."),
	caducado: markForTranslation("The code has expired: ask for a new one on the receiving device."),
	rechazado: markForTranslation("The other device didn't accept the transfer."),
	ocupado: markForTranslation("The other device is already receiving from someone: wait a moment."),
	version: markForTranslation(
		"The two devices have different versions of the app: update them both.",
	),
	no_admite: markForTranslation(
		'That device didn\'t let the connection in. Close and reopen "Receive" on it, or use its code.',
	),
	no_espera: markForTranslation(
		"The other device isn't waiting for a deck. Open “Receive” on it and use the new code.",
	),
	no_esta: markForTranslation("That device is no longer nearby: check the list again."),
	uno_mismo: markForTranslation("That code belongs to this same device."),
	conexion: markForTranslation(
		'Couldn\'t reach the other device. Check that you both have internet and that it still has the app open on "Receive".',
	),
	cortado: markForTranslation(
		"The connection dropped. Anything that had fully arrived has been saved: try again with better coverage.",
	),
	sin_espacio: markForTranslation(
		"There isn't enough free space on this device. Free up some space or choose only the original cards.",
	),
	otro_sin_espacio: markForTranslation(
		"The other device doesn't have enough free space. It can free up some space or receive only the original cards.",
	),
	tiempo: markForTranslation("The other device took too long to respond."),
	protocolo: markForTranslation("The other device sent something this app doesn't understand."),
	mdns: markForTranslation("This device can't look for others on the local network."),
	huella: markForTranslation("The deck arrived damaged and wasn't saved. Try again."),
	paquete: markForTranslation("The other device sent something this app doesn't understand."),
	oferta: markForTranslation("The other device sent something this app doesn't understand."),
	oferta_grande: markForTranslation("That's too many decks to send at once: send fewer."),
	falta_resolucion: markForTranslation("Choose what to do with the decks you already have."),
	sin_oferta: markForTranslation("There's nothing left to choose."),
	enviando: markForTranslation("A transfer is already in progress."),
	decks: markForTranslation("Choose between 1 and 32 decks."),
};

/**
 * A deck transfer error in one sentence: the text of its `motivo` if it is here and, otherwise, the
 * general one for its code (`mensaje`, that of `useLang`).
 */
export function errorText(
	e: AppError | unknown,
	t: (es: string, vars?: Record<string, string | number>) => string,
	message: (e: unknown) => string,
): string {
	const reason = (e as AppError | undefined)?.params?.motivo;
	const text = reason ? REASONS[reason] : undefined;
	return text ? t(text) : message(e);
}

/** Is this a “Receive” code (`PBD1-…`) or pasted text that looks like one? */
export function looksLikeDeckCode(text: string): boolean {
	return text.replace(/\s+/g, "").startsWith("PBD1-");
}
