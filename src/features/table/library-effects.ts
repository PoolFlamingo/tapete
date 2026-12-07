import { useEffect } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import { onEffect } from "./effects";
import { seedDraw } from "./flip";
import { useNoAnimations } from "./fps";

const SHAKE_MS = 300;

/** The library pile of this player on the board being seen, if painted. */
const pileOf = (player: PlayerId) =>
	document.querySelector<HTMLElement>(`[data-library="${player}"]`);

/**
 * What the library of the board shows (screen only, from the effects bus): the cards that are
 * drawn fly from it to the hand, and shuffling makes it shake for 300 ms. With "Reduce
 * animations" it does nothing: the result is already there.
 */
export function useLibraryEffects(player: PlayerId) {
	const calm = useNoAnimations();
	useEffect(() => {
		if (calm) return;
		return onEffect((e) => {
			if (e.player !== player) return;
			const pile = pileOf(player);
			if (!pile) return;
			if (e.kind === "draw" && e.cards.length > 0) {
				const r = pile.getBoundingClientRect();
				seedDraw(e.cards, { x: r.left + r.width / 2, y: r.top + r.height / 2 });
			} else if (e.kind === "shuffle") {
				pile.animate(
					[
						{ translate: "0 0", rotate: "0deg" },
						{ translate: "-3px 0", rotate: "-4deg" },
						{ translate: "3px 0", rotate: "4deg" },
						{ translate: "-2px 0", rotate: "-2deg" },
						{ translate: "0 0", rotate: "0deg" },
					],
					{ duration: SHAKE_MS, easing: "ease-in-out" },
				);
			}
		});
	}, [calm, player]);
}
