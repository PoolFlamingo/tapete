import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Endpoint } from "@/bindings/Endpoint";
import type { Event } from "@/bindings/Event";
import type { GeneralView } from "@/bindings/GeneralView";
import type { GhostBlock } from "@/bindings/GhostBlock";
import type { GhostBoard } from "@/bindings/GhostBoard";
import type { GhostLife } from "@/bindings/GhostLife";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";
import { sameEndpoint } from "../combat-logic";
import { ghostName } from "../mobile/life-logic";

/**
 * **The ghosts that fight, on the screen** (pure logic; the engine's part is
 * `table_engine::ghosts`). Their creatures are cards on the battlefield of a seat that is not a
 * player's: `players` does not have it, and whoever writes a name goes through `seatName`.
 */

/** The first seat of a ghost (`table_engine::ghosts::FIRST_GHOST_SEAT`). */
export const FIRST_GHOST_SEAT = 200;

type T = (source: string, vars?: Record<string, string | number>) => string;
type Ghosts = Partial<Pick<GeneralView, "ghost" | "extraGhosts">> | null | undefined;

export type FightingGhost = {
	/** Its place among the others (`null`: the first one), like in `ghost-life.tsx`. */
	other: number | null;
	life: GhostLife;
	board: GhostBoard;
};

/** The ghosts that have a battlefield, in order. */
export function fightingGhosts(g: Ghosts): FightingGhost[] {
	const all = [g?.ghost ?? null, ...(g?.extraGhosts ?? [])];
	return all.flatMap((life, i) =>
		life?.board ? [{ other: i === 0 ? null : i - 1, life, board: life.board }] : [],
	);
}

export const endpointOf = (other: number | null): Endpoint =>
	other === null ? { type: "ghost" } : { type: "otherGhost", id: other };

/** The seat whose creatures defend against what attacks this ghost (`null`: it does not fight). */
export function seatOfEndpoint(g: Ghosts, e: Endpoint): PlayerId | null {
	if (e.type !== "ghost" && e.type !== "otherGhost") return null;
	const other = e.type === "ghost" ? null : e.id;
	return fightingGhosts(g).find((f) => f.other === other)?.board.seat ?? null;
}

/** Whoever sits there: a player or a ghost that fights. */
export function seatName(
	m: {
		players: Record<number, Pick<PlayerView, "name"> | undefined>;
		general?: Ghosts;
	},
	seat: PlayerId,
	t: T,
): string {
	const player = m.players[seat];
	if (player) return player.name;
	if (seat < FIRST_GHOST_SEAT) return "?";
	const others = m.general?.extraGhosts?.length ?? 0;
	const ghost = fightingGhosts(m.general).find((f) => f.board.seat === seat);
	// One that is no longer there keeps the number it had.
	const other = ghost
		? ghost.other
		: seat === FIRST_GHOST_SEAT
			? null
			: seat - FIRST_GHOST_SEAT - 1;
	return ghostName(t, other, ghost ? others : Math.max(1, others));
}

/**
 * What this ghost answered the last time it was asked whether it blocks (`ghostBlocks`), or `null`
 * if it has not been asked since something else attacked it, a combat was closed or the turn passed.
 */
export function lastAnswer(log: readonly Event[], ghost: Endpoint): GhostBlock[] | null {
	for (let i = log.length - 1; i >= 0; i--) {
		const c = log[i]?.change;
		if (c?.type === "restore") return null;
		if (c?.type !== "action") continue;
		const a = c.action.type === "perPlayer" ? c.action.action : c.action;
		switch (a.type) {
			case "ghostBlocks":
				if (sameEndpoint(a.ghost, ghost)) return c.ghosts?.type === "blocks" ? c.ghosts.blocks : [];
				break;
			case "arrow":
				if (a.kind === "attack" && sameEndpoint(a.to, ghost)) return null;
				break;
			case "attackFromPile":
				if (a.parts.some(([to]) => sameEndpoint(to, ghost))) return null;
				break;
			case "resolveCombat":
				if (sameEndpoint(a.against, ghost)) return null;
				break;
			case "passTurn":
			case "skipTurn":
				return null;
		}
	}
	return null;
}

/** Whether a ghost has somebody to block with: an untapped creature that is there. */
export function canBlock(ids: readonly CardId[], cards: Record<CardId, CardView | undefined>) {
	return ids.some((id) => {
		const c = cards[id];
		return c?.origin?.info.isCreature === true && !c.tapped && !c.phasedOut;
	});
}
