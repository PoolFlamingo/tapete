import type { PlanarFace } from "@/bindings/PlanarFace";
import { type DieType, geometry, withResult } from "./geometry";
import type { RollPiece } from "./queue";

/**
 * What is painted on each face: the die's numbers already swapped so that the
 * face that is read carries the engine's result. The three levels share it (in
 * CSS and 2D there is no physics: they choose the face that is read).
 */

/** The planar die is a d6: 1 = planeswalk, 6 = chaos (opposite), the rest blank. */
export const PLANAR_VALUE: Record<PlanarFace, number> = { planeswalk: 1, caos: 6, nada: 2 };

/** A piece's model (the coin has none). */
export function dieTypeOf(p: RollPiece): DieType | null {
	if (p.forma === "dado") return p.tipo;
	if (p.forma === "planar") return 6;
	return null;
}

/** The value that has to be read on a die (or on the planar one). */
export function pieceValue(p: RollPiece): number {
	if (p.forma === "dado") return p.valor;
	if (p.forma === "planar") return PLANAR_VALUE[p.cara];
	return 0;
}

/** The face numbers with `face` (the one read) carrying the result. */
export function paintedValues(p: RollPiece, face: number): number[] {
	const t = dieTypeOf(p);
	if (t === null) return [];
	return withResult(geometry(t), face, pieceValue(p));
}

/** The face that already carries the result (for the levels without physics). */
export function resultFace(p: RollPiece): number {
	const t = dieTypeOf(p);
	if (t === null) return 0;
	return Math.max(0, geometry(t).valores.indexOf(pieceValue(p)));
}
