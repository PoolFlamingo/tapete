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
 * La lógica pura de las pantallas de pasar decks (sin React ni Rust): lo que
 * elige la persona de cada deck de la oferta y qué hace falta para poder
 * seguir. La pantalla solo pinta esto; lo decide aquí.
 */

/** Lo que la persona ha elegido de un deck de la oferta. */
export type Choice = {
	eleccion: EleccionPasar;
	/** Solo cuenta si el deck ya existe aquí y no se ha dicho «No». */
	resolucion: ResolucionPasar | null;
};

/** Al llegar la oferta: todo «con proxies» (o el deck tal cual) y nada resuelto. */
export function initialChoices(offer: ReviewedDeck[]): Choice[] {
	return offer.map(() => ({ eleccion: "conProxies", resolucion: null }));
}

/** Los decks aceptados que ya existen aquí y aún no dicen qué hacer. */
export function unresolvedConflicts(offer: ReviewedDeck[], chosen: Choice[]): number[] {
	return offer
		.map((d, i) => (d.conflicto && chosen[i]?.eleccion !== "no" && !chosen[i]?.resolucion ? i : -1))
		.filter((i) => i >= 0);
}

/** ¿Se acepta al menos un deck? */
export function anythingLeft(chosen: Choice[]): boolean {
	return chosen.some((e) => e.eleccion !== "no");
}

/** Se puede mandar la respuesta: algo aceptado y nada por resolver. */
export function canRespond(offer: ReviewedDeck[], chosen: Choice[]): boolean {
	return chosen.length === offer.length && unresolvedConflicts(offer, chosen).length === 0;
}

/** Lo que se manda a Rust. */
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

/** Los decks de aquí que se van a reemplazar (sus ids). */
export function replacedDecks(offer: ReviewedDeck[], chosen: Choice[]): string[] {
	return offer.flatMap((d, i) => {
		const e = chosen[i];
		return d.conflicto && e && e.eleccion !== "no" && e.resolucion === "reemplazar"
			? [d.conflicto.deckId]
			: [];
	});
}

/** «Solo cartas originales» solo tiene sentido si el deck trae proxies. */
export function optionsFor(d: ReviewedDeck): EleccionPasar[] {
	return d.deck.proxies ? ["conProxies", "soloOriginales", "no"] : ["conProxies", "no"];
}

/** Cuál de las dos copias es más reciente, para el aviso de «ya lo tienes». */
export function whichIsNewer(m: Newer): "aqui" | "llega" | "igual" | "desconocido" {
	return m;
}

/** Lo que pesa algo, en una frase corta (`1,2 MB`, `340 KB`). */
export function formatBytes(bytes: number, locale = "es"): string {
	const n = (v: number, dec: number) =>
		new Intl.NumberFormat(locale, { maximumFractionDigits: dec }).format(v);
	if (bytes < 1024) return `${n(bytes, 0)} B`;
	if (bytes < 1024 * 1024) return `${n(bytes / 1024, 0)} KB`;
	if (bytes < 1024 * 1024 * 1024)
		return `${n(bytes / 1024 / 1024, bytes < 10 * 1024 * 1024 ? 1 : 0)} MB`;
	return `${n(bytes / 1024 / 1024 / 1024, 1)} GB`;
}

/** Lo que pesa un paquete en este modo. */
export function packageSize(i: PackageInfo | undefined, mode: ModoPaquete): number {
	if (!i) return 0;
	return mode === "optimizado"
		? i.tamanoOptimizado
		: mode === "original"
			? i.tamano
			: i.tamanoOriginales;
}

/** El código de 8 cifras en dos grupos de cuatro (`1234 5678`). */
export function formatDigits(c: string): string {
	return c.length === 8 ? `${c.slice(0, 4)} ${c.slice(4)}` : c;
}

/** Lo que falta para que caduque el código, como `4:32` (nunca negativo). */
export function countdown(expiresMs: number, nowMs: number): string {
	const s = Math.max(0, Math.ceil((expiresMs - nowMs) / 1000));
	return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Cuánto va (0–100) el deck que se mueve, sumando los que ya acabaron. */
export function percent(p: ProgresoPasar | null): number {
	if (!p || p.decksTotal === 0) return 0;
	const deck = p.total > 0 ? p.hechos / p.total : 0;
	return Math.min(100, Math.round(((p.decksHechos + deck) / p.decksTotal) * 100));
}

/** Hay un intercambio en curso que cerrar la pantalla cancelaría. */
export function isReceiverBusy(e: ReceiverState | null): boolean {
	return !!e && ["peticion", "conectado", "oferta", "recibiendo"].includes(e.fase);
}

export function isReceiverDone(e: ReceiverState | null): boolean {
	return !!e && ["terminado", "cancelado", "caducado", "error"].includes(e.fase);
}

export function isSenderBusy(e: SenderState | null): boolean {
	return !!e && !["terminado", "cancelado", "error"].includes(e.fase);
}

/** Los textos de lo que puede salir mal. Los datos de Rust solo traen el `motivo`. */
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
 * Un error de pasar decks en una frase: el texto de su `motivo` si lo tiene
 * aquí y, si no, el general de su código (`mensaje`, el de `useLang`).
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

/** ¿Es este código de «Recibir» (`PBD1-…`) o un texto pegado que lo parece? */
export function looksLikeDeckCode(text: string): boolean {
	return text.replace(/\s+/g, "").startsWith("PBD1-");
}
