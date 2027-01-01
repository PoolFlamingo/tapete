import type { GhostAttack } from "@/bindings/GhostAttack";
import type { GhostClash } from "@/bindings/GhostClash";
import type { GhostsDo } from "@/bindings/GhostsDo";
import type { GhostTurn } from "@/bindings/GhostTurn";
import type { Table } from "@/stores/table-store";
import { creatureName } from "./creatures";
import { FIRST_GHOST_SEAT, seatName } from "./logic";

type T = (source: string, vars?: Record<string, string | number>) => string;
type Seats = Pick<Table, "players"> & Partial<Pick<Table, "general" | "cards">>;

/** What a ghost played in its turn, or `null` if nothing. Without `mana`, only its creatures. */
function played(g: GhostTurn, t: T, mana: boolean): string | null {
	if (g.out) return t("it is out of the game");
	const what = mana && g.land ? [t("a land")] : [];
	if (mana && g.rocks > 0) what.push(t("a mana rock"));
	for (const c of g.creatures) what.push(`${creatureName(c.name, t)} ${c.power}/${c.toughness}`);
	return what.length > 0 ? what.join(", ") : null;
}

/** «Ghost 2 attacks Ghost 3: 4 damage»: what they do to each other. */
export function clashText(c: GhostClash, m: Seats, t: T): string {
	const what = attackText(c, m, t);
	if (!c.dead?.length) return what;
	// A token is no longer anywhere: its name travels in the event.
	const names = c.dead.map(
		(id, i) => c.deadNames?.[i] || (m.cards?.[id]?.origin?.name ?? t("a card")),
	);
	return `${what} (${t("dead: {cards}", { cards: names.map((n) => creatureName(n, t)).join(", ") })})`;
}

function attackText(c: GhostClash, m: Seats, t: T): string {
	const vars = { from: seatName(m, c.from, t), to: seatName(m, c.to, t), n: c.damage };
	if (!c.hurts) return t("{from} attacks {to}", vars);
	return c.damage > 0
		? t("{from} attacks {to}: {n} damage", vars)
		: t("{from} attacks {to}: blocked", vars);
}

/** «Ghost 1 attacks you: Wolf, Bear», one per ghost and target. */
function attackTexts(attacks: readonly GhostAttack[], m: Seats, t: T): string[] {
	const name = (id: number) => creatureName(m.cards?.[id]?.origin?.name ?? t("a card"), t);
	const groups = new Map<string, { from: string; to: string; who: string[] }>();
	for (const a of attacks) {
		// Its creature may be dead by now, so its owner; one that was given to it, its controller.
		const c = m.cards?.[a.card];
		const seat =
			a.from ?? (c && c.owner < FIRST_GHOST_SEAT ? c.controller : (c?.owner ?? FIRST_GHOST_SEAT));
		const from = seatName(m, seat, t);
		const to =
			a.to.type === "card" ? name(a.to.id) : a.to.type === "player" ? seatName(m, a.to.id, t) : "?";
		const g = groups.get(`${from}\n${to}`) ?? { from, to, who: [] };
		g.who.push(a.name ? creatureName(a.name, t) : name(a.card));
		groups.set(`${from}\n${to}`, g);
	}
	return [...groups.values()].map((g) =>
		t("{from} attacks {to} with {cards}", { from: g.from, to: g.to, cards: g.who.join(", ") }),
	);
}

/**
 * What the ghosts that fight did when the turn passed: «Ghost 1: a land, Wolf 3/3 · Ghost 1 attacks
 * Ana with Bear · Ghost 2 attacks Ghost 3: 4 damage». The log tells everything; the notice, without
 * `mana`: a land every turn is no news, and their side already counts it.
 */
export function ghostTurnsText(
	g: GhostsDo | undefined,
	m: Seats,
	t: T,
	{ mana = true }: { mana?: boolean } = {},
): string {
	if (g?.type !== "turn") return "";
	return [
		...g.turns.flatMap((x) => {
			const what = played(x, t, mana);
			return what === null ? [] : [`${seatName(m, x.seat, t)}: ${what}`];
		}),
		...attackTexts(g.attacks ?? [], m, t),
		...(g.clashes ?? []).map((c) => clashText(c, m, t)),
	].join(" · ");
}
