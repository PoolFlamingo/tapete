/**
 * La zona que se marca al recortar la ilustración de una carta, con el dedo:
 * se agarra una esquina para cambiarla de tamaño, el interior para moverla o
 * el exterior para marcar otra desde cero. Todo en fracciones de la carta
 * (0–1); los radios, en px, porque un dedo agarra más ancho que un ratón.
 */
export type Rect = { x: number; y: number; w: number; h: number };
export type ScreenPoint = { x: number; y: number };
export type Grip = "nuevo" | "mover" | "nw" | "ne" | "sw" | "se";

const CORNERS = ["nw", "ne", "sw", "se"] as const;
type Corner = (typeof CORNERS)[number];
const OPPOSITE: Record<Corner, Corner> = { nw: "se", ne: "sw", sw: "ne", se: "nw" };

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

/** Las esquinas de una zona. */
export function cornerOf(z: Rect, which: Corner): ScreenPoint {
	return {
		x: which === "nw" || which === "sw" ? z.x : z.x + z.w,
		y: which === "nw" || which === "ne" ? z.y : z.y + z.h,
	};
}

/**
 * Qué agarra un toque en `p`: la esquina más cercana si cae a menos de
 * `radio` px, si no el interior de la zona (mover) o el exterior (otra nueva).
 * `marco` es el tamaño de la carta en px.
 */
export function gripAt(
	zone: Rect,
	p: ScreenPoint,
	frame: { w: number; h: number },
	radius: number,
): Grip {
	let best: Grip | null = null;
	let distance = radius;
	for (const e of CORNERS) {
		const c = cornerOf(zone, e);
		const d = Math.hypot((p.x - c.x) * frame.w, (p.y - c.y) * frame.h);
		if (d <= distance) {
			distance = d;
			best = e;
		}
	}
	if (best) return best;
	const inside = p.x >= zone.x && p.x <= zone.x + zone.w && p.y >= zone.y && p.y <= zone.y + zone.h;
	return inside && zone.w > 0 && zone.h > 0 ? "mover" : "nuevo";
}

const between = (a: ScreenPoint, b: ScreenPoint): Rect => ({
	x: Math.min(a.x, b.x),
	y: Math.min(a.y, b.y),
	w: Math.abs(a.x - b.x),
	h: Math.abs(a.y - b.y),
});

/**
 * La zona tras arrastrar desde `inicio` hasta `p`, partiendo de `base` (la que
 * había al tocar). Mover la deja dentro de la carta sin cambiarle el tamaño;
 * cambiar una esquina fija la contraria (y se puede pasar al otro lado).
 */
export function dragRect(grip: Grip, base: Rect, start: ScreenPoint, p: ScreenPoint): Rect {
	if (grip === "nuevo") return between({ x: clamp01(start.x), y: clamp01(start.y) }, p);
	if (grip === "mover") {
		return {
			...base,
			x: Math.min(1 - base.w, Math.max(0, base.x + p.x - start.x)),
			y: Math.min(1 - base.h, Math.max(0, base.y + p.y - start.y)),
		};
	}
	const moved = cornerOf(base, grip);
	const opposite = cornerOf(base, OPPOSITE[grip]);
	return between(opposite, {
		x: clamp01(moved.x + p.x - start.x),
		y: clamp01(moved.y + p.y - start.y),
	});
}
