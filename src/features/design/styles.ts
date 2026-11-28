import type { CardDesign } from "@/bindings/CardDesign";
import type { Collection } from "@/bindings/Collection";
import type { DesignStyle } from "@/bindings/DesignStyle";
import type { PackInfo } from "@/bindings/PackInfo";
import type { PackStyle } from "@/bindings/PackStyle";
import { STYLES } from "./texts";

/**
 * **Built-in styles and the frame pack's own styles** in a single selector. A custom style is
 * stored as `packStyle` (its id in the pack) with `style` = its built-in style (the one it falls
 * back to if the pack does not have it). In the selector, custom ones appear as `pack:<id>`.
 */
const PREFIX = "pack:";

type T = (es: string) => string;

/** The frame pack a card is painted with. */
export function effectivePack(d: CardDesign, collections: Collection[]): string {
	const col = collections.find((c) => c.id === d.collection);
	return d.frame?.pack ?? col?.frame.pack ?? "builtin";
}

/** A pack's own styles. */
export function ownStylesOf(packs: PackInfo[], pack: string): PackStyle[] {
	return packs.find((p) => p.id === pack)?.packStyles ?? [];
}

/**
 * The pack style a stored id names: by its id or by another one it answers to (Tapete's own packs
 * renamed some, and a card or a collection may store either).
 */
export function findOwnStyle(own: PackStyle[], id: string): PackStyle | undefined {
	return own.find((e) => e.id === id) ?? own.find((e) => e.otherIds.includes(id));
}

/**
 * The name of a pack style or variant in the interface language; if the pack does not provide it,
 * the English one; if not even that, its id.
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
		...STYLES.map((e) => ({ value: e.value as string, label: t(e.label) })),
		...own.map((e) => ({
			value: `${PREFIX}${e.id}`,
			label: nameInLanguage(e.names, lang, e.id),
		})),
	];
	// A custom one this pack does not have (the pack was changed): it stays visible.
	if (current && !options.some((o) => o.value === current)) {
		options.push({ value: current, label: current.slice(PREFIX.length) });
	}
	return options;
}

/**
 * The selector value. With no custom style chosen, if the pack does not provide the built-in one
 * and Rust says which of its own it paints it with (`sustitutos`), that one: the selector shows the
 * frame that is actually seen.
 */
export function styleValue(style: DesignStyle, packStyle?: string | null, pack?: PackInfo): string {
	if (packStyle) {
		return `${PREFIX}${findOwnStyle(pack?.packStyles ?? [], packStyle)?.id ?? packStyle}`;
	}
	const substitute = pack?.substitutes[style];
	return substitute ? `${PREFIX}${substitute}` : style;
}

/** What is chosen in the selector, as `style` + `packStyle`. */
export function chooseStyle(
	value: string,
	own: PackStyle[],
	current: DesignStyle,
): { style: DesignStyle; packStyle: string | undefined } {
	if (!value.startsWith(PREFIX)) return { style: value as DesignStyle, packStyle: undefined };
	const id = value.slice(PREFIX.length);
	const p = own.find((e) => e.id === id);
	return { style: p?.base ?? current, packStyle: id };
}
