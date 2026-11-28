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
		"Ese es el código de una partida (empieza por PB1-). Aquí hace falta el de «Recibir un deck» (empieza por PBD1-).",
	),
	codigo_de_deck: markForTranslation(
		"Ese es el código de «Recibir un deck» (empieza por PBD1-), no el de una partida.",
	),
	codigo: markForTranslation("Ese código no es válido: cópialo entero, empieza por PBD1-."),
	caducado: markForTranslation("El código ha caducado: pide otro en el equipo que recibe."),
	rechazado: markForTranslation("El otro equipo no ha aceptado el envío."),
	ocupado: markForTranslation("El otro equipo ya está recibiendo de alguien: espera un momento."),
	version: markForTranslation(
		"Los dos equipos tienen versiones distintas de la app: actualizadlos.",
	),
	no_admite: markForTranslation(
		"Ese equipo no ha admitido la conexión. Cierra y vuelve a abrir «Recibir» en él, o usa su código.",
	),
	no_espera: markForTranslation(
		"El otro equipo no está esperando un deck. Abre «Recibir» en él y usa el código nuevo.",
	),
	no_esta: markForTranslation("Ese equipo ya no está cerca: mira la lista otra vez."),
	uno_mismo: markForTranslation("Ese código es de este mismo equipo."),
	conexion: markForTranslation(
		"No se ha podido llegar al otro equipo. Comprobad que los dos tenéis internet y que sigue con la app abierta en «Recibir».",
	),
	cortado: markForTranslation(
		"Se ha cortado la conexión. Lo que ya había llegado entero se ha guardado: volved a intentarlo con mejor cobertura.",
	),
	sin_espacio: markForTranslation(
		"No hay espacio libre suficiente en este equipo. Libera espacio o elige solo las cartas originales.",
	),
	otro_sin_espacio: markForTranslation(
		"Al otro equipo no le queda espacio libre suficiente. Puede liberar espacio o recibir solo las cartas originales.",
	),
	tiempo: markForTranslation("El otro equipo ha tardado demasiado en responder."),
	protocolo: markForTranslation("El otro equipo ha mandado algo que esta app no entiende."),
	mdns: markForTranslation("Este equipo no puede buscar otros en la red local."),
	huella: markForTranslation("El deck ha llegado dañado y no se ha guardado. Probad otra vez."),
	paquete: markForTranslation("El otro equipo ha mandado algo que esta app no entiende."),
	oferta: markForTranslation("El otro equipo ha mandado algo que esta app no entiende."),
	oferta_grande: markForTranslation("Son demasiados decks para enviar de una vez: manda menos."),
	falta_resolucion: markForTranslation("Elige qué hacer con los decks que ya tienes."),
	sin_oferta: markForTranslation("Ya no hay nada que elegir."),
	enviando: markForTranslation("Ya hay un envío en marcha."),
	decks: markForTranslation("Elige entre 1 y 32 decks."),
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
