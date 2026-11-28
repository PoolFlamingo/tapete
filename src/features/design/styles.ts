import type { CardDesign } from "@/bindings/CardDesign";
import type { Collection } from "@/bindings/Collection";
import type { DesignStyle } from "@/bindings/DesignStyle";
import type { PackInfo } from "@/bindings/PackInfo";
import type { PackStyle } from "@/bindings/PackStyle";
import { STYLES } from "./texts";

/**
 * **Estilos de serie y estilos propios del pack de marcos** en un mismo
 * selector. Un estilo propio se guarda como `estiloPack` (su id en el pack)
 * con `style` = su estilo de serie (al que se cae si el pack no lo tiene).
 * En el selector, los propios van como `pack:<id>`.
 */
const PREFIX = "pack:";

type T = (es: string) => string;

/** El pack de marcos con el que se pinta una carta. */
export function effectivePack(d: CardDesign, collections: Collection[]): string {
	const col = collections.find((c) => c.id === d.collection);
	return d.frame?.pack ?? col?.frame.pack ?? "builtin";
}

/** Los estilos propios de un pack. */
export function ownStylesOf(packs: PackInfo[], pack: string): PackStyle[] {
	return packs.find((p) => p.id === pack)?.estilosPropios ?? [];
}

/**
 * El nombre de un estilo o variante de un pack en el idioma de la interfaz;
 * si el pack no lo trae, el inglés; si tampoco, su id.
 */
export function nameInLanguage(
	names: { [k in string]?: string },
	lang: string,
	id: string,
): string {
	return names[lang] ?? names.en ?? id;
}

export function styleOptions(t: T, lang: string, own: PackStyle[], current?: string) {
	const options = [
		...STYLES.map((e) => ({ valor: e.valor as string, etiqueta: t(e.etiqueta) })),
		...own.map((e) => ({
			valor: `${PREFIX}${e.id}`,
			etiqueta: nameInLanguage(e.nombres, lang, e.id),
		})),
	];
	// Uno propio que este pack no tiene (se cambió de pack): sigue a la vista.
	if (current && !options.some((o) => o.valor === current)) {
		options.push({ valor: current, etiqueta: current.slice(PREFIX.length) });
	}
	return options;
}

/**
 * El valor del selector. Sin estilo propio elegido, si el pack no trae el de
 * serie y Rust dice con cuál de los suyos lo pinta (`sustitutos`), ese: el
 * selector enseña el marco que se ve de verdad.
 */
export function styleValue(style: DesignStyle, packStyle?: string | null, pack?: PackInfo): string {
	if (packStyle) return `${PREFIX}${packStyle}`;
	const substitute = pack?.sustitutos[style];
	return substitute ? `${PREFIX}${substitute}` : style;
}

/** Lo elegido en el selector como `style` + `estiloPack`. */
export function chooseStyle(
	value: string,
	own: PackStyle[],
	current: DesignStyle,
): { style: DesignStyle; estiloPack: string | undefined } {
	if (!value.startsWith(PREFIX)) return { style: value as DesignStyle, estiloPack: undefined };
	const id = value.slice(PREFIX.length);
	const p = own.find((e) => e.id === id);
	return { style: p?.base ?? current, estiloPack: id };
}
