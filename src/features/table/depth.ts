import { type RefObject, useEffect, useRef } from "react";

/**
 * **The table's 3D effect** (Settings > Table > "3D effect", off by default):
 * the card being dragged lifts off the playmat and tilts with the movement, like
 * a card being held, and comes down when released. It is screen-only: Rust and
 * the engine know nothing about it.
 *
 * The tilt is written into CSS variables of the container (`--rx`, `--ry`,
 * `--alto`) on each frame, without going through React: dragging already
 * repaints its own things with each pointer move and this must not add more.
 */

/** How noticeable the effect is (Settings > Table > "3D effect depth"). */
export type Intensity3d = "suave" | "media" | "intensa" | "extrema";

/** What each depth level changes. */
export type Preset3d = {
	/** Perspective distance, in px: the smaller, the more it distorts when tilting. */
	perspectiva: number;
	/** The most the dragged card tilts, in degrees. */
	inclinacion: number;
	/** Degrees per px/s of speed. */
	porVelocidad: number;
	/** How much it grows when picked up (0.07 = 7 %). */
	escala: number;
	/** Multiplies the length and blur of the shadows. */
	sombra: number;
	/** How far back the hand leans, in degrees. */
	mano: number;
};

export const PRESETS_3D: Record<Intensity3d, Preset3d> = {
	suave: {
		perspectiva: 1300,
		inclinacion: 9,
		porVelocidad: 0.008,
		escala: 0.04,
		sombra: 0.7,
		mano: 8,
	},
	media: {
		perspectiva: 900,
		inclinacion: 16,
		porVelocidad: 0.012,
		escala: 0.07,
		sombra: 1,
		mano: 14,
	},
	intensa: {
		perspectiva: 650,
		inclinacion: 24,
		porVelocidad: 0.017,
		escala: 0.11,
		sombra: 1.4,
		mano: 22,
	},
	extrema: {
		perspectiva: 450,
		inclinacion: 32,
		porVelocidad: 0.022,
		escala: 0.16,
		sombra: 1.9,
		mano: 30,
	},
};

export const INTENSITIES_3D: Intensity3d[] = ["suave", "media", "intensa", "extrema"];

/** How much it lifts when picked up (1 = the preset's full scale and shadow). */
export const HELD_LIFT = 1;

/**
 * The tilt corresponding to a speed (px/s): towards where it moves, the leading
 * edge goes down and the trailing one goes up (it rotates around the point where
 * it is held). Capped by the preset, so that it does not turn edge-on.
 */
export function tiltFor(
	vx: number,
	vy: number,
	p: Preset3d = PRESETS_3D.media,
): { rx: number; ry: number } {
	const cap = (v: number) => Math.max(-p.inclinacion, Math.min(p.inclinacion, v));
	// `+ 0` turns the -0 of a zero speed into 0.
	return { rx: cap(-vy * p.porVelocidad) + 0, ry: cap(vx * p.porVelocidad) + 0 };
}

/** A spring step: it gets a fraction closer to its target on each frame. */
export function approach(current: number, target: number, fraction = 0.22): number {
	const n = current + (target - current) * fraction;
	return Math.abs(target - n) < 0.01 ? target : n;
}

type State = {
	x: number;
	y: number;
	t: number;
	vx: number;
	vy: number;
	rx: number;
	ry: number;
	alto: number;
	cogida: boolean;
	raf: number;
};

/**
 * Animates the tilt and height of what is dragged in `ref`, which follows the
 * point `x`, `y`. `held`: still in the hand (on release it comes down to the
 * playmat). Without `active` it does nothing (the effect off or "Reduce
 * animations").
 */
export function useTilt(
	ref: RefObject<HTMLElement | null>,
	x: number,
	y: number,
	held: boolean,
	active: boolean,
	preset: Preset3d,
): void {
	const e = useRef<State>({
		x,
		y,
		t: performance.now(),
		vx: 0,
		vy: 0,
		rx: 0,
		ry: 0,
		alto: 0,
		cogida: held,
		raf: 0,
	});

	useEffect(() => {
		if (!active) return;
		const s = e.current;
		const now = performance.now();
		// Pointer events can arrive together: a minimum time avoids huge speeds from
		// dividing by almost nothing.
		const dt = Math.max(12, now - s.t) / 1000;
		s.vx = s.vx * 0.5 + ((x - s.x) / dt) * 0.5;
		s.vy = s.vy * 0.5 + ((y - s.y) / dt) * 0.5;
		s.x = x;
		s.y = y;
		s.t = now;
		s.cogida = held;
		const el0 = ref.current;
		if (el0) {
			el0.style.setProperty("--p3d-persp", `${preset.perspectiva}px`);
			el0.style.setProperty("--p3d-escala", String(preset.escala));
			el0.style.setProperty("--p3d-sombra", String(preset.sombra));
		}
		const step = () => {
			// Standing still, the speed fades out and the card straightens.
			s.vx *= 0.82;
			s.vy *= 0.82;
			const target = s.cogida ? tiltFor(s.vx, s.vy, preset) : { rx: 0, ry: 0 };
			s.rx = approach(s.rx, target.rx);
			s.ry = approach(s.ry, target.ry);
			s.alto = approach(s.alto, s.cogida ? HELD_LIFT : 0, s.cogida ? 0.25 : 0.35);
			const el = ref.current;
			if (el) {
				el.style.setProperty("--rx", s.rx.toFixed(2));
				el.style.setProperty("--ry", s.ry.toFixed(2));
				el.style.setProperty("--alto", s.alto.toFixed(3));
			}
			const still =
				Math.abs(s.vx) < 1 &&
				Math.abs(s.vy) < 1 &&
				s.rx === target.rx &&
				s.ry === target.ry &&
				s.alto === (s.cogida ? HELD_LIFT : 0);
			s.raf = still ? 0 : requestAnimationFrame(step);
		};
		if (!s.raf) s.raf = requestAnimationFrame(step);
	}, [ref, x, y, held, active, preset]);

	useEffect(
		() => () => {
			if (e.current.raf) cancelAnimationFrame(e.current.raf);
		},
		[],
	);
}

/**
 * The style (with `rounded-carta`) of a card dragged with the effect: perspective, the
 * container's tilt and scale (`useTilt`, with the preset's `--p3d-*` variables)
 * and a shadow that moves away and blurs the higher it goes, shifted to the
 * opposite side of the tilt (the light comes from above).
 */
export const LIFTED_STYLE: React.CSSProperties = {
	transform:
		"perspective(var(--p3d-persp, 900px)) rotateX(calc(var(--rx, 0) * 1deg)) rotateY(calc(var(--ry, 0) * 1deg)) scale(calc(1 + var(--alto, 0) * var(--p3d-escala, 0.07)))",
	boxShadow:
		"calc((var(--ry, 0) * -0.8px + var(--alto, 0) * 10px) * var(--p3d-sombra, 1)) calc((var(--rx, 0) * 0.8px + var(--alto, 0) * 22px) * var(--p3d-sombra, 1)) calc((8px + var(--alto, 0) * 26px) * var(--p3d-sombra, 1)) rgba(0, 0, 0, calc(0.35 + var(--alto, 0) * 0.2)), 0 2px 6px rgba(0, 0, 0, 0.4)",
	transformStyle: "preserve-3d",
};

/**
 * The hand's variables with the effect (`HAND_3D` in `table-card.tsx`): the
 * perspective, how far back it leans and the preset's shadow.
 */
export function handVars(p: Preset3d): React.CSSProperties {
	return {
		"--mano-persp": `${Math.round(p.perspectiva * 0.78)}px`,
		"--mano-giro": `${p.mano}deg`,
		"--mano-sombra": String(p.sombra),
	} as React.CSSProperties;
}
