import type { CardMarker } from "@/bindings/CardMarker";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import type { ParsedDecklist } from "@/bindings/ParsedDecklist";
import type { ParsedLine } from "@/bindings/ParsedLine";
import { markForTranslation } from "@/components/language-provider";
import { emptySlots, newId } from "./deck-ops";

/** Lo que va al dorso de una carta al imprimir a doble cara (para «Ver reversos»). */
export function backImage(c: DeckCard, deck: Deck): FaceImage | null {
	if (c.back.kind === "dfc" || c.back.kind === "custom") return c.back.image;
	return deck.defaultBack;
}

/** Una carta propia a partir de una imagen subida. */
export function customCard(img: FaceImage, name: string): DeckCard {
	const [base] = emptySlots(1);
	return {
		...base,
		id: newId(),
		source: { kind: "custom" },
		front: img,
		meta: { ...base.meta, name: name },
	};
}

/**
 * El nombre de carta que da un fichero: sin carpeta ni extensión y sin la
 * numeración que suelen llevar las carpetas de proxies («0001 - », «T003 - »,
 * «12. ») ni las marcas de cara o de repetido del final («(1)», «~2»), como
 * los que saca «Exportar imágenes». Si no queda nada, el nombre tal cual.
 */
export function nameFromFile(path: string): string {
	const f = (path.split(/[\\/]/).pop() ?? path).replace(/\.[^.]+$/, "");
	const clean = f
		.replace(/^[A-Za-z]?\d{1,4}\s*[-–._]\s*/, "")
		.replace(/\s+(\(\d{1,2}\)|~\d+)$/, "")
		.trim();
	return clean || f.trim();
}

export type Badge = {
	texto: string;
	tono: "info" | "aviso" | "error" | "marca";
	ayuda: string;
};

/** Las marcas fijas de una carta del deck (`DeckCard.marca`), con su texto. */
export const MARKS: Record<CardMarker, { nombre: string; insignia: string; ayuda: string }> = {
	variante: {
		nombre: markForTranslation("Variante de diseño"),
		insignia: markForTranslation("VARIANTE"),
		ayuda: markForTranslation(
			"Otra versión de una carta que ya está: se escogerá una. De sus copias solo cuenta una para el mazo.",
		),
	},
	opcional: {
		nombre: markForTranslation("Opcional"),
		insignia: markForTranslation("OPCIONAL"),
		ayuda: markForTranslation("Puede ir o no: no cuenta para el mazo."),
	},
	banquillo: {
		nombre: markForTranslation("Banquillo"),
		insignia: markForTranslation("BANQUILLO"),
		ayuda: markForTranslation("Del banquillo (sideboard): no cuenta para el mazo."),
	},
	copia: {
		nombre: markForTranslation("Copia (hace de ficha)"),
		insignia: markForTranslation("COPIA"),
		ayuda: markForTranslation(
			"Una carta que hace de ficha (la copia de un Clone, un cambiaformas…): no cuenta para el mazo y en la mesa sale entre las fichas.",
		),
	},
};

/** Las marcas que se pintan sobre una carta (CUSTOM, ↩ EN, LOWRES…). */
export function cardBadges(c: DeckCard): Badge[] {
	const mark: Badge[] = c.marca
		? [{ texto: MARKS[c.marca].insignia, tono: "marca", ayuda: MARKS[c.marca].ayuda }]
		: [];
	return [...mark, ...ownBadges(c)];
}

function ownBadges(c: DeckCard): Badge[] {
	// Una carta diseñada se pinta aquí: lo de la imagen de Scryfall no aplica.
	if (c.design)
		return [
			c.design.status === "ready"
				? {
						texto: "PROXY",
						tono: "info",
						ayuda: markForTranslation("Diseñada en la app, lista para imprimir"),
					}
				: {
						texto: markForTranslation("BORRADOR"),
						tono: "aviso",
						ayuda: markForTranslation("Diseñada en la app, todavía en borrador"),
					},
		];
	const out: Badge[] = [];
	if (c.source.kind === "custom")
		out.push(
			c.source.scryfallId
				? {
						texto: "CUSTOM ↔",
						tono: "info",
						ayuda: markForTranslation("Imagen propia vinculada a su carta de Scryfall"),
					}
				: c.source.externa
					? {
							// Una ficha que Scryfall no tiene (Cockatrice): también vinculada.
							texto: "CUSTOM ↔",
							tono: "info",
							ayuda: markForTranslation("Imagen propia vinculada a una ficha de Cockatrice"),
						}
					: { texto: "CUSTOM", tono: "info", ayuda: markForTranslation("Imagen propia") },
		);
	if (c.meta.langFallback)
		out.push({
			texto: "↩ EN",
			tono: "aviso",
			ayuda: markForTranslation("No existe en el idioma pedido: se ha quedado en inglés"),
		});
	const st = c.meta.imageStatus;
	if (st === "lowres")
		out.push({
			texto: "LOWRES",
			tono: "aviso",
			ayuda: markForTranslation("Scryfall solo tiene un escaneo de baja resolución"),
		});
	if (st === "placeholder")
		out.push({
			texto: "PLACEHOLDER",
			tono: "error",
			ayuda: markForTranslation("Scryfall aún no tiene la imagen real"),
		});
	if (st === "missing")
		out.push({
			texto: "MISSING",
			tono: "error",
			ayuda: markForTranslation("Scryfall no tiene imagen"),
		});
	return out;
}

/**
 * La lista que vuelve a pedir a Scryfall las cartas no fijadas, una línea por
 * copia, para cambiarles el idioma («Reaplicar idioma»). Devuelve también qué
 * carta va con cada línea.
 */
export function listToReapply(cards: DeckCard[]): {
	lista: ParsedDecklist;
	ids: string[];
} {
	const lines: ParsedLine[] = [];
	const ids: string[] = [];
	for (const c of cards) {
		if (c.locked || c.source.kind !== "scryfall" || !c.meta.name) continue;
		ids.push(c.id);
		lines.push({
			lineNo: lines.length + 1,
			raw: c.meta.name,
			kind: "card",
			qty: 1,
			name: c.meta.name,
			set: c.meta.set,
			collector: c.meta.collectorNumber,
			foil: false,
			section: "main",
			included: true,
			error: null,
		});
	}
	return { lista: { lines, cardCount: lines.length, invalidCount: 0 }, ids };
}

/**
 * Aplica el resultado de «Reaplicar idioma»: cada línea resuelta trae la
 * carta nueva en orden; las no resueltas (por número de línea) se saltan y la
 * carta se queda como estaba. Se conservan id, retoques y fijado.
 */
export function applyReapplied(
	cards: DeckCard[],
	ids: string[],
	fresh: DeckCard[],
	unresolved: number[],
): DeckCard[] {
	const excluded = new Set(unresolved);
	const byId = new Map<string, DeckCard>();
	let k = 0;
	ids.forEach((id, i) => {
		if (excluded.has(i + 1)) return;
		const n = fresh[k++];
		if (n) byId.set(id, n);
	});
	return cards.map((c) => {
		const n = byId.get(c.id);
		if (!n) return c;
		const back = c.back.kind === "custom" ? c.back : n.back;
		return { ...n, id: c.id, edits: c.edits, locked: c.locked, back: back };
	});
}
