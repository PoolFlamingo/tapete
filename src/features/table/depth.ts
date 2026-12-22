import { type RefObject, useEffect, useRef } from "react";

/**
 * **The table's 3D effect** (Settings > Table > "3D effect", on by default):
 * the card being dragged lifts off the playmat, and the hand rests on it with
 * some thickness. It is screen-only: Rust and the engine know nothing about it.
 *
 * 🛑 **The tilt is just enough to read as 3D** (Pablo, 2026-12-06: the first
 * version, up to 32° with a close perspective, was exaggerated and looked bad).
 * A far perspective and a few degrees; most of the depth comes from light: the
 * height (it grows a little and its shadow moves away and blurs), a shadow that
 * stays behind when it moves fast, as if it were in the air, and a glint that
 * slides across the card as it turns, like a real reflection.
 *
 * The values are written into CSS variables of the container (`--rx`, `--ry`,
 * `--lift`, `--sx`, `--sy`, `--gx`) on each frame, without going through React:
 * dragging already repaints its own things with each pointer move and this must
 * not add more.
 */

/** How noticeable the effect is (Settings > Table > "3D effect depth"). */
export type Intensity3d = "soft" | "medium" | "strong" | "extreme";

/** What each depth level changes. */
export type Preset3d = {
	/** Perspective distance, in px: far, so that tilting does not deform the card. */
	perspective: number;
	/** The most the dragged card tilts, in degrees (a few: just enough to read as 3D). */
	tilt: number;
	/** Degrees per px/s of speed. */
	bySpeed: number;
	/** How far the shadow falls when the card is lifted, in px (the light comes from above). */
	height: number;
	/** How much it grows when picked up (0.07 = 7 %). */
	scale: number;
	/** Multiplies the blur and darkness of the shadows. */
	shadow: number;
	/** Px the shadow stays behind per px/s of speed. */
	trail: number;
	/** The most the shadow stays behind, in px. */
	trailMax: number;
	/** How bright the glint that crosses the lifted card is (0 to 1). */
	glint: number;
	/** How far the shadow of a card in the hand falls on the playmat, in px. */
	hand: number;
	/** How far back a card in the hand leans, in degrees. */
	handTilt: number;
};

export const PRESETS_3D: Record<Intensity3d, Preset3d> = {
	soft: {
		perspective: 1800,
		tilt: 3,
		bySpeed: 0.003,
		height: 10,
		scale: 0.03,
		shadow: 0.75,
		trail: 0.006,
		trailMax: 6,
		glint: 0.12,
		hand: 4,
		handTilt: 4,
	},
	medium: {
		perspective: 1500,
		tilt: 5,
		bySpeed: 0.005,
		height: 16,
		scale: 0.05,
		shadow: 1,
		trail: 0.009,
		trailMax: 10,
		glint: 0.2,
		hand: 6,
		handTilt: 6,
	},
	strong: {
		perspective: 1250,
		tilt: 7,
		bySpeed: 0.007,
		height: 24,
		scale: 0.07,
		shadow: 1.25,
		trail: 0.012,
		trailMax: 15,
		glint: 0.28,
		hand: 9,
		handTilt: 8,
	},
	extreme: {
		perspective: 1050,
		tilt: 9,
		bySpeed: 0.009,
		height: 34,
		scale: 0.09,
		shadow: 1.55,
		trail: 0.016,
		trailMax: 22,
		glint: 0.36,
		hand: 12,
		handTilt: 10,
	},
};

export const INTENSITIES_3D: Intensity3d[] = ["soft", "medium", "strong", "extreme"];

/** How much it lifts when picked up (1 = the preset's full height, scale and shadow). */
export const HELD_LIFT = 1;

/**
 * How far the shadow stays behind at a speed (px/s): opposite to where it moves,
 * like something in the air whose shadow cannot keep up with it. Capped by the
 * preset, so that it never separates from the card.
 */
export function trailFor(
	vx: number,
	vy: number,
	p: Preset3d = PRESETS_3D.medium,
): { sx: number; sy: number } {
	const cap = (v: number) => Math.max(-p.trailMax, Math.min(p.trailMax, v));
	// `+ 0` turns the -0 of a zero speed into 0.
	return { sx: cap(-vx * p.trail) + 0, sy: cap(-vy * p.trail) + 0 };
}

/**
 * The tilt corresponding to a speed (px/s): towards where it moves, the leading
 * edge goes down and the trailing one goes up (it turns around the point where it
 * is held). Capped by the preset: a few degrees, never edge-on.
 */
export function tiltFor(
	vx: number,
	vy: number,
	p: Preset3d = PRESETS_3D.medium,
): { rx: number; ry: number } {
	const cap = (v: number) => Math.max(-p.tilt, Math.min(p.tilt, v));
	return { rx: cap(-vy * p.bySpeed) + 0, ry: cap(vx * p.bySpeed) + 0 };
}

/**
 * Where the glint is, from -1 to 1, for a turn of `ry` degrees: the reflection
 * slides across the card as it turns, like on a real card under a lamp.
 */
export function glintFor(ry: number, p: Preset3d = PRESETS_3D.medium): number {
	return Math.max(-1, Math.min(1, -ry / p.tilt)) + 0;
}

/**
 * How far the eye is from a card that turns over (`card-plane.tsx`), in px. The turn goes through
 * its edge, so the rule of the few degrees does not apply to it, but the one of the far
 * perspective does: closer than this, the near side swells and the card looks like rubber.
 */
export const FLIP_PERSPECTIVE = 1000;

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
	sx: number;
	sy: number;
	gx: number;
	height: number;
	held: boolean;
	raf: number;
};

/**
 * Animates the tilt, the height, the shadow and the glint of what is dragged in `ref`,
 * which follows the point `x`, `y`. `held`: still in the hand (on release it
 * comes down to the playmat). Without `active` it does nothing (the effect off or
 * "Reduce animations").
 */
export function useLift(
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
		sx: 0,
		sy: 0,
		gx: 0,
		height: 0,
		held: held,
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
		s.held = held;
		const el0 = ref.current;
		if (el0) {
			el0.style.setProperty("--p3d-persp", `${preset.perspective}px`);
			el0.style.setProperty("--p3d-height", String(preset.height));
			el0.style.setProperty("--p3d-scale", String(preset.scale));
			el0.style.setProperty("--p3d-shadow", String(preset.shadow));
			el0.style.setProperty("--p3d-glint", String(preset.glint));
		}
		const step = () => {
			// Standing still, the speed fades out and the shadow catches up with the card.
			s.vx *= 0.82;
			s.vy *= 0.82;
			const turn = s.held ? tiltFor(s.vx, s.vy, preset) : { rx: 0, ry: 0 };
			const target = s.held ? trailFor(s.vx, s.vy, preset) : { sx: 0, sy: 0 };
			s.rx = approach(s.rx, turn.rx, 0.18);
			s.ry = approach(s.ry, turn.ry, 0.18);
			s.sx = approach(s.sx, target.sx);
			s.sy = approach(s.sy, target.sy);
			const glint = glintFor(s.ry, preset);
			s.gx = approach(s.gx, glint, 0.2);
			s.height = approach(s.height, s.held ? HELD_LIFT : 0, s.held ? 0.25 : 0.35);
			const el = ref.current;
			if (el) {
				el.style.setProperty("--rx", s.rx.toFixed(2));
				el.style.setProperty("--ry", s.ry.toFixed(2));
				el.style.setProperty("--sx", s.sx.toFixed(2));
				el.style.setProperty("--sy", s.sy.toFixed(2));
				el.style.setProperty("--gx", s.gx.toFixed(3));
				el.style.setProperty("--lift", s.height.toFixed(3));
			}
			const still =
				Math.abs(s.vx) < 1 &&
				Math.abs(s.vy) < 1 &&
				s.rx === turn.rx &&
				s.ry === turn.ry &&
				s.sx === target.sx &&
				s.sy === target.sy &&
				s.gx === glint &&
				s.height === (s.held ? HELD_LIFT : 0);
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
 * The style (with `rounded-card`) of a card dragged with the effect: a far
 * perspective and the container's few degrees of tilt, it grows a little with the
 * height (`useLift`, with the preset's `--p3d-*` variables) and casts two shadows, the contact one, which fades as it rises, and the one of the
 * height, which falls further, blurs and stays behind with the movement.
 */
export const LIFTED_STYLE: React.CSSProperties = {
	transform:
		"perspective(var(--p3d-persp, 1500px)) rotateX(calc(var(--rx, 0) * 1deg)) rotateY(calc(var(--ry, 0) * 1deg)) scale(calc(1 + var(--lift, 0) * var(--p3d-scale, 0.05)))",
	boxShadow: [
		"0 1px 3px rgba(0, 0, 0, calc(0.45 - var(--lift, 0) * 0.3))",
		"calc(var(--sx, 0) * 1px + var(--lift, 0) * var(--p3d-height, 16) * 0.35px) calc(var(--sy, 0) * 1px + var(--lift, 0) * var(--p3d-height, 16) * 1px) calc((6px + var(--lift, 0) * 22px) * var(--p3d-shadow, 1)) rgba(0, 0, 0, calc((0.3 + var(--lift, 0) * 0.15) * var(--p3d-shadow, 1)))",
	].join(", "),
};

/**
 * The card's thickness (with `relative` on the card): a thin light line on its top
 * edge and a dark one on the bottom, painted over the image (an inset shadow
 * would go under it and not be seen). Whole classes for Tailwind.
 */
export const CARD_EDGE =
	"after:pointer-events-none after:absolute after:inset-0 after:rounded-[inherit] after:content-[''] after:[box-shadow:inset_0_1px_0_rgba(255,255,255,0.25),inset_0_-1.5px_0_rgba(0,0,0,0.4)]";

/**
 * The glint over a lifted card (`Lifted` in `board.tsx`): a soft diagonal band of
 * light that slides as the card turns (`--gx`) and only shows while it is in the
 * air (`--lift`).
 */
export const GLINT_STYLE: React.CSSProperties = {
	backgroundImage:
		"linear-gradient(115deg, transparent 30%, rgba(255, 255, 255, 0.9) 50%, transparent 70%)",
	backgroundSize: "260% 100%",
	backgroundPositionX: "calc(50% + var(--gx, 0) * 45%)",
	opacity: "calc(var(--lift, 0) * var(--p3d-glint, 0.2))",
	mixBlendMode: "soft-light",
};

/**
 * The hand's variables with the effect (`HAND_3D` in `table-card.tsx`): the
 * perspective, how far back it leans, and how far and dark its shadow falls on
 * the playmat.
 */
export function handVars(p: Preset3d): React.CSSProperties {
	return {
		"--hand-persp": `${Math.round(p.perspective * 0.8)}px`,
		"--hand-tilt": `${p.handTilt}deg`,
		"--hand-drop": `${p.hand}px`,
		"--hand-shadow": String(p.shadow),
	} as React.CSSProperties;
}
