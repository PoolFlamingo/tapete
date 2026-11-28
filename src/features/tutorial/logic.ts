/**
 * La parte pura del tutorial: dónde va la tarjeta y qué versión de cada paso
 * se cuenta según cómo se toca la app. `tutorial.tsx` solo pinta.
 */

export type Rect = { x: number; y: number; w: number; h: number };

/** Ancho de la tarjeta y distancias a la zona y a los bordes (px). */
export const WIDTH = 320;
export const GAP = 14;
export const MARGIN = 16;

/**
 * Dónde va la tarjeta (escritorio y tableta): a la derecha de la zona, a la
 * izquierda, debajo o encima (lo primero que quepa), y si no cabe en ningún
 * lado, en el centro.
 */
export function cardPlacement(
	r: Rect | null,
	height: number,
	vw: number,
	vh: number,
): { left: number; top: number } {
	const centered = { left: (vw - WIDTH) / 2, top: Math.max(MARGIN, (vh - height) / 2) };
	if (!r) return centered;
	const clampY = (y: number) => Math.min(Math.max(MARGIN, y), vh - height - MARGIN);
	const clampX = (x: number) => Math.min(Math.max(MARGIN, x), vw - WIDTH - MARGIN);
	if (r.x + r.w + GAP + WIDTH + MARGIN <= vw) return { left: r.x + r.w + GAP, top: clampY(r.y) };
	if (r.x - GAP - WIDTH >= MARGIN) return { left: r.x - GAP - WIDTH, top: clampY(r.y) };
	if (r.y + r.h + GAP + height + MARGIN <= vh) return { left: clampX(r.x), top: r.y + r.h + GAP };
	if (r.y - GAP - height >= MARGIN) return { left: clampX(r.x), top: r.y - GAP - height };
	return centered;
}

/**
 * En móvil la tarjeta ocupa todo el ancho y se pega arriba o abajo (sobre las
 * zonas seguras), del lado contrario a la zona resaltada. Sin zona, abajo.
 */
export function mobileSide(r: Rect | null, vh: number): "arriba" | "abajo" {
	if (!r) return "abajo";
	return r.y + r.h / 2 > vh / 2 ? "arriba" : "abajo";
}

/**
 * Un paso del tutorial. `tactil` es lo que cambia cuando se toca con el dedo:
 * el texto (o el título) sin clic derecho, teclas ni ratón encima, y/o otra
 * zona (`ancla: ""` = ninguna, la tarjeta sale en el centro).
 */
export interface BaseStep {
	ancla?: string;
	titulo: string;
	texto: string;
	tactil?: { ancla?: string; titulo?: string; texto?: string };
}

export function applyFormFactor<T extends BaseStep>(
	steps: T[],
	touch: boolean,
): Omit<T, "tactil">[] {
	return steps.map((p) => {
		const { tactil: alt, ...rest } = p;
		if (!touch || !alt) return rest;
		return {
			...rest,
			ancla: alt.ancla === undefined ? p.ancla : alt.ancla || undefined,
			titulo: alt.titulo ?? p.titulo,
			texto: alt.texto ?? p.texto,
		};
	});
}
