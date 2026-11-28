import type { CardDesign } from "@/bindings/CardDesign";
import type { FaceSettings } from "@/bindings/FaceSettings";

/**
 * **Own style and tweaks for each face** (cards with two printed faces). The card stores its own
 * (style, variant, frame, emblem and options) and a face can carry `faces[i].ajustes`: with them,
 * that face is painted with its own and not with the card's. The Card, Frame and Fine tuning tabs
 * edit “a design”: for a face with its own tweaks they are given the projected design (`project`)
 * and what they change goes back to its tweaks (`updateOnFace`), so they know nothing about faces.
 */

type DesignUpdater = (f: (d: CardDesign) => CardDesign) => void;

/** Does this face have its own tweaks? */
export const hasSettings = (d: CardDesign, face: number): boolean =>
	d.faces[face]?.settings !== undefined;

/** What a face can carry on its own, out of the card's settings. */
export function cardFaceSettings(d: CardDesign): FaceSettings {
	return {
		style: d.style,
		packStyle: d.packStyle,
		packVariant: d.packVariant,
		frame: d.frame,
		emblem: d.emblem,
		options: d.options,
	};
}

/** The design as the face sees it: with its tweaks in place of the card's. */
export function project(d: CardDesign, face: number): CardDesign {
	const a = d.faces[face]?.settings;
	return a ? { ...d, ...a } : d;
}

/**
 * An updater like `change` for the projected design of `face`: what `f` changes of style, frame,
 * emblem and options goes to the face's tweaks, and the rest (collection, status…) to the card.
 * Without its own tweaks, as is.
 */
export function updateOnFace(change: DesignUpdater, face: number): DesignUpdater {
	return (f) =>
		change((d) => {
			if (!hasSettings(d, face)) return f(d);
			const replacement = f(project(d, face));
			const settings = cardFaceSettings(replacement);
			return {
				...replacement,
				...cardFaceSettings(d),
				faces: replacement.faces.map((x, i) => (i === face ? { ...x, settings: settings } : x)),
			};
		});
}

/** Gives the face its own tweaks (by default, the card's) or removes them. */
export function withOwnSettings(d: CardDesign, face: number, own: boolean): CardDesign {
	return {
		...d,
		faces: d.faces.map((f, i) =>
			i === face ? { ...f, settings: own ? cardFaceSettings(d) : undefined } : f,
		),
	};
}
