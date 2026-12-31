import type { AttackerView } from "@/bindings/AttackerView";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Fight } from "@/bindings/Fight";
import type { GeneralView } from "@/bindings/GeneralView";
import type { GhostAttack } from "@/bindings/GhostAttack";
import type { GhostClash } from "@/bindings/GhostClash";
import type { GhostLife } from "@/bindings/GhostLife";
import type { Options } from "@/bindings/Options";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Table } from "@/stores/table-store";
import { myDeaths } from "../combat-logic";
import { FIRST_GHOST_SEAT, fightingGhosts } from "./logic";

/**
 * **The ghosts' attack, on the screen** (pure logic; `table_engine::ghosts::attack` decides it).
 * When the turn is passed the ghosts play and, if any attacks the player, the turn stops
 * (`Turn.ghosts`) until the player passes again: «My turn».
 */

type Cards = Record<CardId, CardView | undefined>;
type TurnView = Pick<GeneralView, "turn"> | null | undefined;

/** Whether the ghosts have attacked and the turn waits for the player's answer. */
export const isAttackWaiting = (g: TurnView): boolean => g?.turn.ghosts != null;

export type AttackGroup = {
	/** The ghost they belong to. */
	seat: PlayerId;
	attackers: AttackerView[];
	/** What they would deal if nothing is done. */
	damage: number;
};

/** The attackers of a combat by ghost, in the order of their seats. */
export function groupsOf(attackers: readonly AttackerView[], cards: Cards): AttackGroup[] {
	const groups = new Map<PlayerId, AttackGroup>();
	for (const a of attackers) {
		const seat = cards[a.card]?.controller ?? 0;
		const g = groups.get(seat) ?? { seat, attackers: [], damage: 0 };
		g.attackers.push(a);
		g.damage += Math.max(0, a.damage) * a.count;
		groups.set(seat, g);
	}
	return [...groups.values()].sort((a, b) => a.seat - b.seat);
}

/** Up to how many attackers of several ghosts are seen one by one from the start. */
const SEEN_WHOLE = 4;

/** Whether each ghost starts folded in one row: several of them, with many creatures. */
export const startsFolded = (groups: readonly AttackGroup[]): boolean =>
	groups.length > 1 && groups.reduce((n, g) => n + g.attackers.length, 0) > SEEN_WHOLE;

/**
 * Why this creature attacks, if it is one of a ghost's attack that waits and nobody blocks it yet.
 * It is what the ghost thought before the blocks: next to one it would contradict it («nothing of
 * yours can block it»).
 */
export const reasonOf = (
	g: TurnView,
	{ card, blockers }: Pick<AttackerView, "card" | "blockers">,
): GhostAttack["why"] | null =>
	blockers.length > 0 ? null : (g?.turn.ghosts?.attacks.find((a) => a.card === card)?.why ?? null);

export const clashesOf = (g: TurnView): readonly GhostClash[] => g?.turn.ghosts?.clashes ?? [];

type Limits = Pick<Options, "poisonLimit" | "commanderDamageLimit"> | null | undefined;

/** Whether a ghost would be out: life, poison or a commander (`table_engine::ghosts::is_out`). */
export const isGhostOut = (f: GhostLife, limits: Limits): boolean =>
	f.life <= 0 ||
	(f.poison ?? 0) >= (limits?.poisonLimit ?? 10) ||
	Object.values(f.commanderDamage).some((n) => (n ?? 0) >= (limits?.commanderDamageLimit ?? 21));

/** Whether there were ghosts that fight and none is left in the game. */
export function allGhostsOut(m: Pick<Table, "general" | "options">): boolean {
	const all = fightingGhosts(m.general);
	return all.length > 0 && all.every((f) => isGhostOut(f.life, m.options));
}

export type PassQuestion =
	/** The attack is still on the table and its damage has not been confirmed. */
	| { kind: "damage" }
	/** The last combat says that these would die and they are still there. */
	| { kind: "deaths"; ids: CardId[] };

/**
 * What must be decided before the turn passes in a game with ghosts that fight, or `null`. The
 * engine forgets both things on passing: the damage would not be dealt, and what should have died
 * would attack the next turn. `dismissed`: the deaths the player already said no to.
 */
export function questionBeforePass(
	m: Pick<Table, "general" | "variants" | "cards" | "me">,
	dismissed: string | null,
): PassQuestion | null {
	const g = m.general;
	if (!g || m.me === null || m.variants?.ghosts == null) return null;
	const coming = isAttackWaiting(g) && fightsAgainst(g, m.me).length > 0;
	if (coming) return { kind: "damage" };
	const ids = myDeaths(g.combatDeaths ?? [], m.cards, m.me, true);
	return ids.length > 0 && ids.join(",") !== dismissed ? { kind: "deaths", ids } : null;
}

/** The combats in which this player is attacked. */
export const fightsAgainst = (g: Pick<GeneralView, "combat">, me: PlayerId): Fight[] =>
	(g.combat?.fights ?? []).filter((f) => f.defender.type === "player" && f.defender.id === me);

/** Of the attackers, the ones a ghost controls and are still there. */
export const ghostAttackers = (fight: Fight, cards: Cards): CardId[] =>
	fight.attackers
		.map((a) => a.card)
		.filter((id) => (cards[id]?.controller ?? 0) >= FIRST_GHOST_SEAT);
