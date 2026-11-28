import type { DeviceSize } from "@/lib/form-factor";

/**
 * Cómo se reparte la biblioteca según la pantalla (plan del móvil, M3.2).
 * Todo puro: las cuentas de columnas se prueban sin pantalla.
 */

export type TileSize = "s" | "m" | "l";

/** Las columnas de la cuadrícula de siempre (escritorio y tableta). */
const COLUMNS: Record<TileSize, string> = {
	s: "grid-cols-[repeat(auto-fill,minmax(140px,1fr))]",
	m: "grid-cols-[repeat(auto-fill,minmax(180px,1fr))]",
	l: "grid-cols-[repeat(auto-fill,minmax(240px,1fr))]",
};

/**
 * Las clases de la rejilla de tarjetas. En el móvil, dos columnas (una por
 * debajo de 360 px de ancho) sea cual sea el tamaño elegido: con el dedo no
 * se elige el tamaño. Con el teléfono en horizontal (600 px o más) caben
 * más: tarjetas de unos 170 px, para que no salgan dos portadas enormes que
 * no caben de alto. En el resto, lo de siempre.
 */
export function gridClasses(size: DeviceSize, card: TileSize): string {
	return size === "movil"
		? "grid-cols-1 gap-2.5 min-[360px]:grid-cols-2 min-[600px]:grid-cols-[repeat(auto-fill,minmax(170px,1fr))]"
		: `${COLUMNS[card]} gap-4`;
}

// ── La lista ─────────────────────────────────────────────────────────────

export interface ListColumn {
	id: string;
	/** Ancho en px (el nombre: el mínimo; se lleva lo que sobre). */
	px: number;
	/** Si no cabe todo, se quitan antes las de número más bajo. */
	quitar?: number;
	/** Las que se quedan en el móvil, si caben. */
	movil?: boolean;
}

export interface ListOptions {
	/** Hay una casilla para elegir. */
	casillas: boolean;
	movil: boolean;
	/** Con el dedo, el botón «⋯» ocupa más. */
	tactil: boolean;
}

const CHECKBOX_WIDTH = 28;
const COVER_WIDTH = 40;
const MENU = 32;
const TOUCH_MENU = 56;
const GAP = 12;
const ROW_PADDING = 16 + 2;
/** El nombre en el móvil se encoge hasta aquí antes de quitar columnas. */
const MIN_MOBILE_NAME = 120;

/**
 * Las columnas que caben en `ancho`: quita las prescindibles (las de
 * `quitar` más bajo primero) hasta que entren. En el móvil, solo nombre y
 * las marcadas `movil`, y si ni así caben, solo el nombre.
 */
export function columnsThatFit<C extends ListColumn>(all: C[], width: number, o: ListOptions): C[] {
	const menu = o.tactil ? TOUCH_MENU : MENU;
	const measure = (c: C[]) =>
		COVER_WIDTH +
		menu +
		(o.casillas ? CHECKBOX_WIDTH : 0) +
		ROW_PADDING +
		c.reduce((a, x) => a + (o.movil && x.id === "nombre" ? MIN_MOBILE_NAME : x.px), 0) +
		GAP * (c.length + 2);
	if (o.movil) {
		const few = all.filter((c) => c.movil || c.id === "nombre");
		return measure(few) <= width ? few : all.filter((c) => c.id === "nombre");
	}
	let cols = all;
	const turn = all.filter((c) => c.quitar).sort((a, b) => (a.quitar ?? 0) - (b.quitar ?? 0));
	for (const c of turn) {
		if (measure(cols) <= width) break;
		cols = cols.filter((x) => x !== c);
	}
	return cols;
}

/** El `grid-template-columns` de la cabecera y de cada fila. */
export function listTemplate(cols: ListColumn[], o: ListOptions): string {
	const name = (c: ListColumn) => (o.movil ? "minmax(0,1fr)" : `minmax(${c.px}px,1fr)`);
	return `${o.casillas ? "28px " : ""}40px ${cols
		.map((c) => (c.id === "nombre" ? name(c) : `${c.px}px`))
		.join(" ")} ${o.tactil ? `${TOUCH_MENU}px` : `${MENU}px`}`;
}
