/**
 * The pure logic of “Identify by photo”: the tray of recognized cards (that of the dialog and of
 * the live scanner). Without React or Tauri, with tests.
 */
import type { CardSummary } from "@/bindings/CardSummary";
import type { RecognizedCard } from "@/bindings/RecognizedCard";

/** A photo in the tray. */
export interface RecognizedItem {
	clave: string;
	/** `leyendo`: still in Rust; `fallo`: the image could not be read. */
	estado: "leyendo" | "listo" | "fallo";
	/** The file name (gallery and desktop). */
	nombre?: string;
	reconocida?: RecognizedCard;
	/** The card (Scryfall id) that will be used: the proposed one or the one chosen. */
	elegida?: string;
	cantidad: number;
	/** The Rust error, if it failed (`{ code, params }`). */
	error?: unknown;
}

/** The cards that can be chosen for an item: its printings and then the other proposed names. */
export function itemOptions(item: RecognizedItem): CardSummary[] {
	const r = item.reconocida;
	if (!r) return [];
	const seenIds = new Set<string>();
	const v: CardSummary[] = [];
	for (const c of [...r.impresiones.map((i) => i.carta), ...r.candidatas]) {
		if (seenIds.has(c.id)) continue;
		seenIds.add(c.id);
		v.push(c);
	}
	return v;
}

/** The chosen card of an item, if there is one. */
export function chosenCard(item: RecognizedItem): CardSummary | undefined {
	if (!item.elegida) return undefined;
	return itemOptions(item).find((c) => c.id === item.elegida);
}

/** Puts into the tray a photo that is starting to be read. */
export function startItem(items: RecognizedItem[], key: string, name?: string): RecognizedItem[] {
	return [...items, { clave: key, estado: "leyendo", nombre: name, cantidad: 1 }];
}

/**
 * What was recognized in a photo arrives. If there is already another with the same chosen card, it
 * adds to that one (the same card scanned twice is two copies) and this one is removed.
 */
export function resolveItem(
	items: RecognizedItem[],
	key: string,
	r: RecognizedCard,
): RecognizedItem[] {
	const chosen = r.mejor ?? undefined;
	const other = chosen
		? items.find((i) => i.clave !== key && i.estado === "listo" && i.elegida === chosen)
		: undefined;
	if (other) {
		return items
			.filter((i) => i.clave !== key)
			.map((i) => (i.clave === other.clave ? { ...i, cantidad: i.cantidad + 1 } : i));
	}
	const next: RecognizedItem = {
		clave: key,
		estado: "listo",
		reconocida: r,
		elegida: chosen,
		cantidad: 1,
	};
	return items.some((i) => i.clave === key)
		? items.map((i) => (i.clave === key ? { ...next, nombre: i.nombre } : i))
		: [...items, next];
}

/** The photo could not be read. */
export function failItem(items: RecognizedItem[], key: string, error: unknown): RecognizedItem[] {
	return items.map((i) => (i.clave === key ? { ...i, estado: "fallo", error } : i));
}

export function chooseCard(items: RecognizedItem[], key: string, id: string): RecognizedItem[] {
	return items.map((i) => (i.clave === key ? { ...i, elegida: id } : i));
}

export function changeQuantity(
	items: RecognizedItem[],
	key: string,
	quantity: number,
): RecognizedItem[] {
	const n = Math.max(1, Math.min(99, Math.round(quantity)));
	return items.map((i) => (i.clave === key ? { ...i, cantidad: n } : i));
}

export function removeEntries(items: RecognizedItem[], key: string): RecognizedItem[] {
	return items.filter((i) => i.clave !== key);
}

/** What can be added: each chosen card with its quantity, in order. */
export function itemsToAdd(items: RecognizedItem[]): { carta: CardSummary; cantidad: number }[] {
	return items.flatMap((i) => {
		if (i.estado !== "listo") return [];
		const card = chosenCard(i);
		return card ? [{ carta: card, cantidad: i.cantidad }] : [];
	});
}

/** How many copies are ready to add. */
export function total(items: RecognizedItem[]): number {
	return itemsToAdd(items).reduce((n, x) => n + x.cantidad, 0);
}

/** Is any photo still being read? */
export function isReading(items: RecognizedItem[]): boolean {
	return items.some((i) => i.estado === "leyendo");
}
