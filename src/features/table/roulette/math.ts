import type { TableView } from "@/bindings/TableView";

/** A player on the roulette. */
export type Sector = { id: number; name: string; color: string };

/** How fast it spins while the table is being prepared, in degrees per second. */
export const SPIN_SPEED = 480;
/** The shape of the braking: the higher, the longer it takes to stop completely. */
const CURVE = 2.4;
/** How far from the sector's center the needle may end up (not always at the center). */
const SLACK = 0.35;

/** How it brakes: from `desde` to `objetivo` in `ms`. */
export type Braking = { from: number; target: number; ms: number };

const modulo = (x: number, m: number) => ((x % m) + m) % m;

/** A sector's center, in degrees from the top and clockwise. */
export function sectorCenter(i: number, n: number): number {
	return ((i + 0.5) * 360) / n;
}

/**
 * The braking that leaves sector `winner` under the needle (top). It gives
 * between one and two more turns, and the duration comes from the speed it had:
 * this way the wheel does not jerk when going from spinning to braking. `random`
 * (0 to 1) only moves the needle within the sector: who wins has already been
 * decided by Rust.
 */
export function braking(angle: number, winner: number, n: number, random: number): Braking {
	const width = 360 / n;
	const destination = modulo(-sectorCenter(winner, n) + (random * 2 - 1) * SLACK * width, 360);
	const travel = modulo(destination - angle, 360) + 360;
	return {
		from: angle,
		target: angle + travel,
		ms: ((travel * CURVE) / SPIN_SPEED) * 1000,
	};
}

/** The angle `ms` after starting to brake. */
export function brakingAngle(f: Braking, ms: number): number {
	if (ms >= f.ms) return f.target;
	const remaining = 1 - Math.max(0, ms) / f.ms;
	return f.from + (f.target - f.from) * (1 - remaining ** CURVE);
}

/** How many stretches the braking is drawn with: at this many, the straight lines are not noticed. */
const BRAKING_STEPS = 60;

/** The angles of the braking at equal intervals, from the first to the last. */
export function brakingSteps(f: Braking): number[] {
	return Array.from({ length: BRAKING_STEPS + 1 }, (_, i) =>
		brakingAngle(f, (f.ms * i) / BRAKING_STEPS),
	);
}

/** Which sector is under the needle with the wheel rotated `angle` degrees. */
export function sectorUnderNeedle(angle: number, n: number): number {
	return Math.floor(modulo(-angle, 360) / (360 / n));
}

/** A sector's SVG path, centered at (0, 0). */
export function sectorPath(i: number, n: number, r: number): string {
	const point = (degrees: number) => {
		const a = (degrees * Math.PI) / 180;
		return `${(r * Math.sin(a)).toFixed(3)} ${(-r * Math.cos(a)).toFixed(3)}`;
	};
	const start = (i * 360) / n;
	const to = ((i + 1) * 360) / n;
	return `M0 0 L${point(start)} A${r} ${r} 0 0 1 ${point(to)} Z`;
}

/**
 * The name, cut to fit in `maxEm` (the width of a radius of the roulette). A
 * Latin or Cyrillic letter takes about half an `em`; a Japanese, Korean or
 * Chinese one, a whole one. It counts by characters, not by UTF-16 units, so as
 * not to split an emoji.
 */
export function truncateName(name: string, maxEm: number): string {
	const letters = Array.from(name);
	let used = 0;
	for (const [i, c] of letters.entries()) {
		used += (c.codePointAt(0) ?? 0) >= 0x2e80 ? 1 : 0.56;
		if (used > maxEm) return `${letters.slice(0, Math.max(1, i - 1)).join("")}…`;
	}
	return name;
}

/**
 * Is it a freshly opened multiplayer game, with nobody having decided on their
 * hand yet? Anything else (resuming one halfway, returning to one in progress)
 * has already decided who started, and there is nothing to draw.
 */
export function isGameNotStarted(v: Pick<TableView, "players" | "general">): boolean {
	return (
		v.players.length >= 2 &&
		v.general.turn.number === 0 &&
		(v.general.mulligan?.decided.length ?? 0) === 0
	);
}
