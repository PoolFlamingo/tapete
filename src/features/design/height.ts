/**
 * The height of a screen that is actually visible on mobile. The Android keyboard only shrinks the
 * visual viewport (`window.visualViewport`): the window keeps measuring the same and `dvh` does not
 * find out, so whatever was at the bottom gets covered. This gives the height of a container that
 * starts at `arriba` (px from the window edge) cut down to what is visible.
 */
export function visibleHeight(m: {
	/** The container's height without the keyboard. */
	contenedor: number;
	/** Where it starts, relative to the window. */
	arriba: number;
	/** The visual viewport: its height and how far it has scrolled. */
	visualAlto: number;
	visualArriba: number;
}): number {
	const visibleBottom = m.visualArriba + m.visualAlto;
	return Math.max(0, Math.min(m.contenedor, Math.round(visibleBottom - m.arriba)));
}

/** How wide, with their margin, the controls floating on each side of the card are (px). */
export const CARD_CONTROLS = 48;

/** How much height the card takes on the mobile Design screen: smaller while typing, so that the
 *  field fits. */
export function cardHeight(height: number, typing: boolean): number {
	return Math.round(height * (typing ? 0.22 : 0.44));
}

/** The phone in landscape: the width of the card column, which goes at full height, with room on
 *  each side for its controls (`CARD_CONTROLS`). */
export function cardColumnWidth(height: number): number {
	return Math.round((height * 63) / 88) + 2 * CARD_CONTROLS;
}

/** Is this element a field you type into (and therefore the keyboard comes up)? */
export function isTextField(el: { tagName?: string; isContentEditable?: boolean; type?: string }) {
	const tag = el.tagName?.toLowerCase();
	if (el.isContentEditable) return true;
	if (tag === "textarea") return true;
	if (tag !== "input") return false;
	return !["checkbox", "radio", "range", "button", "submit", "color", "file"].includes(
		(el.type ?? "text").toLowerCase(),
	);
}
