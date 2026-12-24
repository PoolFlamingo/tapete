import type { CardView } from "@/bindings/CardView";
import type { PtRow } from "@/bindings/PtRow";
import { linkedSum } from "./linked/logic";

/** A printed power or toughness number ("2", "*", "1+*"). */
function toNumber(s: string | null | undefined): number | null {
	if (s == null) return null;
	const n = Number.parseInt(s, 10);
	return Number.isNaN(n) ? null : n;
}

const PT_COUNTER_PATTERN = /^~?([+-])(\d+)\/([+-])(\d+)$/;

/**
 * What a card's power and toughness counters add up to: each `+X/+Y` or `-X/-Y`
 * (+1/+1, +2/+2, -0/-1…), temporary ones too (`~`), by its amount. The other
 * kinds do not count.
 */
export function counterBonus(counters: Record<string, number>): [number, number] {
	let f = 0;
	let r = 0;
	for (const [kind, n] of Object.entries(counters)) {
		const m = PT_COUNTER_PATTERN.exec(kind);
		if (!m) continue;
		f += (m[1] === "-" ? -1 : 1) * Number(m[2]) * n;
		r += (m[3] === "-" ? -1 : 1) * Number(m[4]) * n;
	}
	return [f + 0, r + 0];
}

/**
 * The power and toughness the card shows on the battlefield: the printed one
 * (or the base a linked effect sets) with the power and toughness counters (+1/+1,
 * −1/−1, +2/+2…), what the linked effects add and the "other" and "until end of
 * turn" rows; the fixed one overrides everything. `null` if the
 * card has no P/T nor anything that changes it. `cambiada`: whether it is not
 * the printed one (it is painted highlighted).
 */
export function ptOf(c: CardView): { f: number; r: number; changed: boolean } | null {
	const linked = linkedSum(c.linked);
	const base = linked.base
		? { f: linked.base[0], r: linked.base[1] }
		: { f: toNumber(c.origin?.info.power), r: toNumber(c.origin?.info.toughness) };
	if (c.pt.fixed) return { f: c.pt.fixed[0], r: c.pt.fixed[1], changed: true };
	const [plusPower, plusToughness] = counterBonus(c.counters);
	const df = plusPower + linked.power + c.pt.others[0] + c.pt.untilEndOfTurn[0];
	const dr = plusToughness + linked.toughness + c.pt.others[1] + c.pt.untilEndOfTurn[1];
	if (base.f === null && base.r === null && df === 0 && dr === 0) return null;
	return {
		f: (base.f ?? 0) + df,
		r: (base.r ?? 0) + dr,
		changed: df !== 0 || dr !== 0 || linked.base !== null,
	};
}

/**
 * What a row of the power and toughness holds in several cards: the value they all have (`null`:
 * nothing set) or `"mixed"` if it is not the same in all of them.
 */
export function sharedPtRow(
	cards: Pick<CardView, "pt">[],
	row: PtRow,
): [number, number] | null | "mixed" {
	const first = cards[0]?.pt[row] ?? null;
	const same = cards.every(({ pt }) => pt[row]?.[0] === first?.[0] && pt[row]?.[1] === first?.[1]);
	return same ? first : "mixed";
}
