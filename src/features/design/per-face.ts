import type { CardDesign } from "@/bindings/CardDesign";
import type { FaceSettings } from "@/bindings/FaceSettings";

/**
 * **Estilo y ajustes propios de cada cara** (cartas de dos caras impresas).
 * La carta guarda lo suyo (estilo, variante, marco, emblema y opciones) y una
 * cara puede llevar `faces[i].ajustes`: con ellos, esa cara se pinta con lo
 * suyo y no con lo de la carta. Las pestañas Carta, Marco y Ajustes finos
 * editan «un diseño»: para la cara con ajustes propios se les da el diseño
 * proyectado (`proyectar`) y lo que cambian vuelve a sus ajustes
 * (`cambiarEnCara`), así no saben nada de caras.
 */

type DesignUpdater = (f: (d: CardDesign) => CardDesign) => void;

/** ¿Esta cara lleva ajustes propios? */
export const hasSettings = (d: CardDesign, face: number): boolean =>
	d.faces[face]?.ajustes !== undefined;

/** Lo de la carta que una cara puede llevar por su cuenta. */
export function cardFaceSettings(d: CardDesign): FaceSettings {
	return {
		style: d.style,
		estiloPack: d.estiloPack,
		variantePack: d.variantePack,
		frame: d.frame,
		emblem: d.emblem,
		options: d.options,
	};
}

/** El diseño tal como lo ve la cara: con sus ajustes en el sitio de los de la carta. */
export function project(d: CardDesign, face: number): CardDesign {
	const a = d.faces[face]?.ajustes;
	return a ? { ...d, ...a } : d;
}

/**
 * Un `cambiar` para el diseño proyectado de `cara`: lo que `f` cambia de
 * estilo, marco, emblema y opciones va a los ajustes de la cara y lo demás
 * (la colección, el estado…) a la carta. Sin ajustes propios, tal cual.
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
				faces: replacement.faces.map((x, i) => (i === face ? { ...x, ajustes: settings } : x)),
			};
		});
}

/** Da a la cara ajustes propios (de partida, los de la carta) o se los quita. */
export function withOwnSettings(d: CardDesign, face: number, own: boolean): CardDesign {
	return {
		...d,
		faces: d.faces.map((f, i) =>
			i === face ? { ...f, ajustes: own ? cardFaceSettings(d) : undefined } : f,
		),
	};
}
