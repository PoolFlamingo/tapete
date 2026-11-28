import type { PlanarFace } from "@/bindings/PlanarFace";
import { type DieType, geometry, withResult } from "./geometry";
import type { RollPiece } from "./queue";

/**
 * Qué se pinta en cada cara: los números del dado ya cambiados para que la
 * cara que se lee lleve el resultado del motor. Lo comparten los tres
 * niveles (en CSS y 2D no hay física: la cara que se lee la eligen ellos).
 */

/** El dado planar es un d6: 1 = planeswalk, 6 = caos (opuestos), lo demás en blanco. */
export const PLANAR_VALUE: Record<PlanarFace, number> = { planeswalk: 1, caos: 6, nada: 2 };

/** El modelo de una pieza (la moneda no tiene). */
export function dieTypeOf(p: RollPiece): DieType | null {
	if (p.forma === "dado") return p.tipo;
	if (p.forma === "planar") return 6;
	return null;
}

/** El valor que tiene que leerse en un dado (o en el planar). */
export function pieceValue(p: RollPiece): number {
	if (p.forma === "dado") return p.valor;
	if (p.forma === "planar") return PLANAR_VALUE[p.cara];
	return 0;
}

/** Los números de las caras con `cara` (la que se lee) llevando el resultado. */
export function paintedValues(p: RollPiece, face: number): number[] {
	const t = dieTypeOf(p);
	if (t === null) return [];
	return withResult(geometry(t), face, pieceValue(p));
}

/** La cara que lleva ya el resultado (para los niveles sin física). */
export function resultFace(p: RollPiece): number {
	const t = dieTypeOf(p);
	if (t === null) return 0;
	return Math.max(0, geometry(t).valores.indexOf(pieceValue(p)));
}
