import type { CardView } from "@/bindings/CardView";
import type { ImageRef } from "@/bindings/ImageRef";

/** What a viewer sees of a card on the table: one of its faces, or its back. */
export type Side = "back" | number;

/** Which side of a card is up for this viewer (a card they do not know shows its back). */
export function sideOf(c: Pick<CardView, "origin" | "faceDown" | "face">): Side {
	return !c.origin || c.faceDown ? "back" : c.face;
}

/** The visible face of a card: its own, or the back if it is face down or unknown. */
export function visibleFace(
	c: Pick<CardView, "origin" | "faceDown" | "face" | "back">,
	showFaceDown = false,
): ImageRef {
	if (!c.origin || (c.faceDown && !showFaceDown)) return c.back;
	return c.origin.faces[c.face] ?? c.origin.faces[0] ?? c.back;
}
