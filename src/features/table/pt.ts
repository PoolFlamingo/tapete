import type { CardView } from "@/bindings/CardView";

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
 * with the power and toughness counters (+1/+1, −1/−1, +2/+2…), the "other" and
 * "until end of turn" rows; the fixed one overrides everything. `null` if the
 * card has no P/T nor anything that changes it. `cambiada`: whether it is not
 * the printed one (it is painted highlighted).
 */
export function ptOf(c: CardView): { f: number; r: number; cambiada: boolean } | null {
	const base = { f: toNumber(c.origen?.info.fuerza), r: toNumber(c.origen?.info.resistencia) };
	if (c.pt.fijo) return { f: c.pt.fijo[0], r: c.pt.fijo[1], cambiada: true };
	const [plusPower, plusToughness] = counterBonus(c.contadores);
	const df = plusPower + c.pt.otros[0] + c.pt.hastaFinDeTurno[0];
	const dr = plusToughness + c.pt.otros[1] + c.pt.hastaFinDeTurno[1];
	if (base.f === null && base.r === null && df === 0 && dr === 0) return null;
	return { f: (base.f ?? 0) + df, r: (base.r ?? 0) + dr, cambiada: df !== 0 || dr !== 0 };
}
