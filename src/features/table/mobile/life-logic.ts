import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import { safeDelta } from "../commander-damage";

/**
 * **The logic of the mobile life screen.** Each target (a player or the
 * solitaire ghost) and each thing counted for it (life, poison, damage from a
 * commander) ends up in the same `Action` the board counters send today; here
 * taps are only batched (a single event per burst, like `PlayerLife`) and the
 * same is spread over several targets.
 */

export type LifeTarget =
	| { kind: "jugador"; id: PlayerId }
	| { kind: "fantasma" }
	/** One of the other ghosts, by its place in `fantasmasExtra`. */
	| { kind: "otroFantasma"; i: number };

/**
 * A ghost's name: "Ghost" if it is the only one and, if there are several, with
 * its number. `other`: its place in `fantasmasExtra` (`null`, the first).
 */
export function ghostName(
	t: (source: string, vars?: Record<string, string | number>) => string,
	other: number | null,
	others: number,
): string {
	if (others === 0) return t("Ghost");
	return t("Ghost {i}", { i: other === null ? 1 : other + 2 });
}

/** What is being counted. */
export type StatKind =
	| { what: "vida" }
	| { what: "veneno" }
	| { what: "comandante"; commander: CardId };

export const sameTarget = (a: LifeTarget, b: LifeTarget): boolean => targetKey(a) === targetKey(b);

function targetKey(o: LifeTarget): string {
	return o.kind === "fantasma" ? "f" : o.kind === "otroFantasma" ? `f${o.i}` : `j${o.id}`;
}

/** The key of a target with a count (where taps are batched). */
export function keyFor(o: LifeTarget, c: StatKind): string {
	const who = targetKey(o);
	return c.what === "comandante" ? `${who}:c${c.commander}` : `${who}:${c.what}`;
}

/**
 * The `Action` of adding `delta` to `c` of `o`. `current`: what it already has
 * (commander damage never goes below 0: what is actually removed is sent).
 * `null` if there is nothing to send.
 */
export function actionFor(o: LifeTarget, c: StatKind, delta: number, current = 0): Action | null {
	if (delta === 0) return null;
	if (c.what === "vida") {
		if (o.kind === "otroFantasma") return { type: "otherGhostLife", ghost: o.i, delta };
		return o.kind === "fantasma"
			? { type: "ghostLife", delta }
			: { type: "life", player: o.id, delta };
	}
	if (c.what === "veneno") {
		if (o.kind === "otroFantasma") return { type: "otherGhostPoison", ghost: o.i, delta };
		return o.kind === "fantasma"
			? { type: "ghostPoison", delta }
			: { type: "poison", player: o.id, delta };
	}
	const d = safeDelta(current, delta);
	if (d === 0) return null;
	if (o.kind === "otroFantasma")
		return {
			type: "otherGhostCommanderDamage",
			ghost: o.i,
			commander: c.commander,
			delta: d,
		};
	return o.kind === "fantasma"
		? { type: "ghostCommanderDamage", commander: c.commander, delta: d }
		: { type: "commanderDamage", player: o.id, commander: c.commander, delta: d };
}

/** How much a tap adds and how much a long press. */
export const TAP_STEP = 1;
export const LONG_STEP = 10;
/** How long the button must be held for it to add 10 at a time, and how often it repeats, in ms. */
export const HOLD_MS = 500;
export const REPEAT_MS = 350;

export interface HoldRepeater {
	/** Finger down: if held, `onHold` fires soon and then repeats. */
	download(): void;
	/** Finger up. Returns `true` if it was a tap (not held long enough). */
	upload(): boolean;
	cancel(): void;
}

/** Holding a ± button: a tap adds 1 and held adds 10, repeatedly. */
export function createHoldRepeater(
	onHold: () => void,
	ms = HOLD_MS,
	every = REPEAT_MS,
): HoldRepeater {
	let wait: ReturnType<typeof setTimeout> | null = null;
	let repeater: ReturnType<typeof setInterval> | null = null;
	let wasHeld = false;
	const stop = () => {
		if (wait !== null) clearTimeout(wait);
		if (repeater !== null) clearInterval(repeater);
		wait = null;
		repeater = null;
	};
	return {
		download() {
			stop();
			wasHeld = false;
			wait = setTimeout(() => {
				wait = null;
				wasHeld = true;
				onHold();
				repeater = setInterval(onHold, every);
			}, ms);
		},
		upload() {
			const wasTap = !wasHeld && wait !== null;
			stop();
			wasHeld = false;
			return wasTap;
		},
		cancel() {
			stop();
			wasHeld = false;
		},
	};
}

/**
 * Batches each key's taps and sends the sum when they stop arriving for `ms` (a
 * single log event per burst, like the board counter). `pendiente` says what is
 * still unsent, to show it.
 */
export interface Accumulator {
	add(key: string, delta: number): void;
	pending(key: string): number;
	/** Sends right away whatever there is (when closing the screen). */
	empty(): void;
}

export function createAccumulator(
	send: (key: string, delta: number) => void,
	notify: () => void,
	ms = 700,
): Accumulator {
	const sums = new Map<string, number>();
	const timers = new Map<string, ReturnType<typeof setTimeout>>();
	const flush = (key: string) => {
		const n = sums.get(key) ?? 0;
		sums.delete(key);
		const r = timers.get(key);
		if (r !== undefined) clearTimeout(r);
		timers.delete(key);
		if (n !== 0) send(key, n);
		notify();
	};
	return {
		add(key, delta) {
			sums.set(key, (sums.get(key) ?? 0) + delta);
			const r = timers.get(key);
			if (r !== undefined) clearTimeout(r);
			timers.set(
				key,
				setTimeout(() => flush(key), ms),
			);
			notify();
		},
		pending: (key) => sums.get(key) ?? 0,
		empty() {
			for (const key of [...sums.keys()]) flush(key);
		},
	};
}

/** The targets left after tapping one: added or removed, and at least one always remains. */
export function toggleTarget(selected: LifeTarget[], o: LifeTarget): LifeTarget[] {
	const isIncluded = selected.some((x) => sameTarget(x, o));
	if (!isIncluded) return [...selected, o];
	return selected.length > 1 ? selected.filter((x) => !sameTarget(x, o)) : selected;
}

/** Just what is needed of a player and of the teams for shared life (2HG). */
type PlayerWithLife = { id: PlayerId; life: number; team: number | null };
type TeamWithLife = { id: number; sharedLife?: number | null };

/** `j`'s team if it shares life (`null` otherwise). */
function sharedTeam(
	j: PlayerWithLife,
	teams: readonly TeamWithLife[] | undefined,
): TeamWithLife | null {
	if (j.team === null) return null;
	const e = teams?.find((x) => x.id === j.team);
	return e && e.sharedLife != null ? e : null;
}

/** A player's counted life: the team's if they share it. */
export function lifeOf(j: PlayerWithLife, teams: readonly TeamWithLife[] | undefined): number {
	return sharedTeam(j, teams)?.sharedLife ?? j.life;
}

/**
 * Who really receives a change of `c` on `o`. With shared life, the team is **a
 * single target** (the teammate with the lowest seat): choosing both does not
 * change it twice and both show the same unsent amount. The rest (poison,
 * commander damage) is per player.
 */
export function countedTarget(
	o: LifeTarget,
	c: StatKind,
	players: Readonly<Record<number, PlayerWithLife>>,
	teams: readonly TeamWithLife[] | undefined,
): LifeTarget {
	if (o.kind !== "jugador" || c.what !== "vida") return o;
	const j = players[o.id];
	if (!j || !sharedTeam(j, teams)) return o;
	const ids = Object.values(players)
		.filter((x) => x.team === j.team)
		.map((x) => x.id);
	return { kind: "jugador", id: Math.min(...ids) };
}

/** The chosen targets without any real repeats (`countedTarget`). */
export function countedTargets(
	selected: readonly LifeTarget[],
	c: StatKind,
	players: Readonly<Record<number, PlayerWithLife>>,
	teams: readonly TeamWithLife[] | undefined,
): LifeTarget[] {
	const seen = new Set<string>();
	const out: LifeTarget[] = [];
	for (const o of selected) {
		const r = countedTarget(o, c, players, teams);
		const key = keyFor(r, c);
		if (seen.has(key)) continue;
		seen.add(key);
		out.push(r);
	}
	return out;
}
