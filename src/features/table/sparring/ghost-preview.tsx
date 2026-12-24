import { type PointerEvent, useEffect } from "react";
import { type EnlargeEvent, hoverAfter } from "../enlarge";
import { LooseFrame } from "../loose-view";
import { useScreen } from "../screen";
import { GhostCardView } from "./ghost-card";

/**
 * **The ghost's card, large.** The ghost's cards are not on the table (they have
 * no `CardId`), so they do not go through `LargeView`: they are pointed at by
 * their name (`useScreen`, `ghost`) from the reaction notice, the log and the
 * ghost button's list, and this view shows them at the size of the large view
 * from Settings, on the same side as that one and above the notice.
 */
export function GhostPreview() {
	const name = useScreen((s) => s.ghost);
	if (name === null) return null;
	return (
		<LooseFrame
			faces={1}
			face={(_, contain) => (
				<GhostCardView name={name} width={488} className="size-full" contain={contain} />
			)}
			onClose={closeGhost}
		/>
	);
}

function closeGhost() {
	useScreen.getState().setGhost(null);
}

/**
 * The handlers to point at a ghost's card by its name. If what is pointed at
 * disappears (the reaction resolves) without releasing the pointer, the view
 * removes itself.
 */
export function useGhostCardHover(name: string) {
	useEffect(
		() => () => {
			if (useScreen.getState().ghost === name) useScreen.getState().setGhost(null);
		},
		[name],
	);
	return {
		// touch: a tap (`onPointerUp` with a finger); entering and leaving are for the mouse.
		onPointerEnter: (e: PointerEvent) => applyEnlarge(name, "enter", e.pointerType),
		onPointerLeave: (e: PointerEvent) => applyEnlarge(name, "leave", e.pointerType),
		onPointerUp: (e: PointerEvent) => applyEnlarge(name, "tap", e.pointerType),
		"data-enlargeable": "" as const,
	};
}

function applyEnlarge(name: string, enlargeEvent: EnlargeEvent, kind: string) {
	const screen = useScreen.getState();
	const next = hoverAfter(screen.ghost, name, enlargeEvent, kind);
	if (next !== undefined && next !== screen.ghost) screen.setGhost(next);
}
