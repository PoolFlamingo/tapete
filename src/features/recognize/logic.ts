/**
 * La lógica pura de «Identificar por foto»: la bandeja de cartas reconocidas
 * (la del diálogo y la del escáner en vivo). Sin React ni Tauri, con tests.
 */
import type { CardSummary } from "@/bindings/CardSummary";
import type { RecognizedCard } from "@/bindings/RecognizedCard";

/** Una foto en la bandeja. */
export interface RecognizedItem {
	clave: string;
	/** `leyendo`: aún en Rust; `fallo`: no se pudo leer la imagen. */
	estado: "leyendo" | "listo" | "fallo";
	/** El nombre del fichero (galería y escritorio). */
	nombre?: string;
	reconocida?: RecognizedCard;
	/** La carta (id de Scryfall) que se usará: la propuesta o la que se elija. */
	elegida?: string;
	cantidad: number;
	/** El error de Rust, si falló (`{ code, params }`). */
	error?: unknown;
}

/** Las cartas que se pueden elegir para un item: sus impresiones y luego los demás nombres propuestos. */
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

/** La carta elegida de un item, si hay alguna. */
export function chosenCard(item: RecognizedItem): CardSummary | undefined {
	if (!item.elegida) return undefined;
	return itemOptions(item).find((c) => c.id === item.elegida);
}

/** Pone en la bandeja una foto que se empieza a leer. */
export function startItem(items: RecognizedItem[], key: string, name?: string): RecognizedItem[] {
	return [...items, { clave: key, estado: "leyendo", nombre: name, cantidad: 1 }];
}

/**
 * Llega lo reconocido de una foto. Si ya hay otra con la misma carta elegida,
 * se suma a esa (la misma carta escaneada dos veces son dos copias) y esta se quita.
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

/** La foto no se pudo leer. */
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

/** Lo que se puede añadir: cada carta elegida con su cantidad, en orden. */
export function itemsToAdd(items: RecognizedItem[]): { carta: CardSummary; cantidad: number }[] {
	return items.flatMap((i) => {
		if (i.estado !== "listo") return [];
		const card = chosenCard(i);
		return card ? [{ carta: card, cantidad: i.cantidad }] : [];
	});
}

/** Cuántas copias hay listas para añadir. */
export function total(items: RecognizedItem[]): number {
	return itemsToAdd(items).reduce((n, x) => n + x.cantidad, 0);
}

/** ¿Queda alguna foto leyéndose? */
export function isReading(items: RecognizedItem[]): boolean {
	return items.some((i) => i.estado === "leyendo");
}
