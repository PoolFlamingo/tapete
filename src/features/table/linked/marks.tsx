import type { CardId } from "@/bindings/CardId";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { useScreen } from "../screen";
import { partnerOf } from "./pairs";

type Mark = "picked" | "reached" | "source" | null;

/**
 * What a card is marked with because of the linked effects: chosen (while cards are being picked),
 * reached by the effect or the card being pointed at (also the one it is paired with), or the source of what the pointed card has.
 */
function useMark(id: CardId): Mark {
	const picked = useScreen((s) => s.mode?.kind === "pick" && s.mode.picked.includes(id));
	const effect = useScreen((s) => s.highlightedEffect);
	// The ones that can be chosen, when not all of them can.
	const eligible = useScreen((s) => s.mode?.kind === "pick" && s.mode.only?.includes(id) === true);
	const mark = useTable((s): Mark => {
		const mine = s.cards[id]?.linked;
		if (effect !== null) return mine?.some((a) => a.effect === effect) ? "reached" : null;
		if (s.over === null || s.over === id) return null;
		if (partnerOf(s.general?.pairs, s.over) === id) return "reached";
		if (mine?.some((a) => a.source === s.over)) return "reached";
		return s.cards[s.over]?.linked?.some((a) => a.source === id) ? "source" : null;
	});
	if (picked) return "picked";
	return eligible ? "reached" : mark;
}

/** The ring of `useMark` over a card. */
export function LinkedMark({ id }: { id: CardId }) {
	const mark = useMark(id);
	if (mark === null) return null;
	return (
		<div
			aria-hidden
			className={cn(
				"pointer-events-none absolute -inset-0.5 z-10 rounded-card",
				mark === "picked" && "bg-primary/25 ring-3 ring-primary",
				mark === "reached" && "ring-2 ring-emerald-400",
				mark === "source" && "ring-2 ring-emerald-400 outline-2 outline-dashed outline-emerald-200",
			)}
		/>
	);
}
