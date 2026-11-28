import { useEffect, useId, useMemo, useRef } from "react";
import { type DiceStyle, METALS } from "./appearance";
import { d4Corners, facePlane, faceRotation, faceText, geometry, type M3 } from "./geometry";
import { dieTypeOf, resultFace } from "./pieces";
import type { DiceRoll, RollPiece } from "./queue";
import { between, generator, randomRotation } from "./random";
import { coinHit, dieHit, tossCoin } from "./sounds";
import { CHAOS, HEADS, PLANESWALK, TAILS } from "./symbols";
import { BACKGROUND_SIZE, faceSlice } from "./textures";

/**
 * **The "light 3D" dice**, low poly, without WebGL or physics, and **without the
 * browser's 3D**: each frame rotates the solid here (`giro`), keeps the faces
 * that look at the player (in a convex solid they never cover each other, so
 * there is no need to sort them) and each one is painted in SVG with the affine
 * transformation that takes it to the screen (orthographic projection).
 *
 * They used to be elements with `matrix3d` and `transform-style: preserve-3d`,
 * but WebKitGTK without acceleration (`HardwareAccelerationPolicy` NEVER, as on
 * machines whose GPU it does not like) does not composite in 3D: it flattened
 * each face separately, the d6 disappeared and the others came out squashed.
 * This looks the same in any web view.
 *
 * The roll falls, bounces and ends with the result face looking at the player,
 * somewhat tilted (`TILT_ANGLE`) so that the volume shows. The light is computed
 * on each frame with the rotated normal. The look (`DiceStyle`) sets the faces'
 * background (`fondo`, from the same canvas as the 3D one) and the number color;
 * the translucent one here is just a bit of transparency.
 */

/** Pixels per geometry unit (the dice measure ~1.2). */
const SCALE = 66;
const DURATION = 1300;
/** The key moments of the animation and the height at each: falls, bounces and stays. */
const KEYFRAME_TIMES = [0, 0.4, 0.62, 0.8, 1];
const HEIGHTS = [80, 0, 16, 0, 0];
/** How much of the path has been covered at each moment. */
const KEYFRAME_PATH = [0, 0.6, 0.82, 0.96, 1];
/** The hits: at which moment and with what force. */
const BOUNCES: [number, number][] = [
	[1, 0.85],
	[3, 0.4],
];
const EASING: [number, number, number, number] = [0.2, 0.7, 0.3, 1];
/** How much the final pose leans towards the viewer (in radians, about X). */
const TILT_ANGLE = -0.42;
/** The coin: diameter and thickness in pixels. */
const COIN = 76;
const THICKNESS = 10;

/** The point of the `EASING` (Bézier) curve at `s`, for `a`/`b` of one axis. */
const curve = (a: number, b: number, s: number) =>
	3 * a * s * (1 - s) ** 2 + 3 * b * s * s * (1 - s) + s ** 3;

/** The `s` at which the curve equals `v` on the axis (`a`, `b`), by bisection. */
function inverseBezier(a: number, b: number, v: number): number {
	let lo = 0;
	let hi = 1;
	for (let i = 0; i < 30; i++) {
		const m = (lo + hi) / 2;
		if (curve(a, b, m) < v) lo = m;
		else hi = m;
	}
	return (lo + hi) / 2;
}

/** From time (0–1) to animation progress (0–1), with the `EASING`. */
function progressAt(t: number): number {
	const [x1, y1, x2, y2] = EASING;
	return curve(y1, y2, inverseBezier(x1, x2, t));
}

/** The time (0–1) at which the animation reaches progress `p`: the inverse of `progressAt`. */
function timeFor(p: number): number {
	const [x1, y1, x2, y2] = EASING;
	return curve(x1, x2, inverseBezier(y1, y2, p));
}

/** Which segment of `KEYFRAME_TIMES` progress `p` falls in and how far into it it is. */
function segmentAt(p: number): [number, number] {
	for (let k = 0; k < KEYFRAME_TIMES.length - 1; k++) {
		if (p <= KEYFRAME_TIMES[k + 1])
			return [k, (p - KEYFRAME_TIMES[k]) / (KEYFRAME_TIMES[k + 1] - KEYFRAME_TIMES[k])];
	}
	return [KEYFRAME_TIMES.length - 2, 1];
}

const mix = (v: number[], k: number, f: number) => v[k] + (v[k + 1] - v[k]) * f;

type Q = [number, number, number, number];

const fromQuaternion = ([x, y, z, w]: Q): M3 => [
	1 - 2 * (y * y + z * z),
	2 * (x * y - z * w),
	2 * (x * z + y * w),
	2 * (x * y + z * w),
	1 - 2 * (x * x + z * z),
	2 * (y * z - x * w),
	2 * (x * z - y * w),
	2 * (y * z + x * w),
	1 - 2 * (x * x + y * y),
];

/** The quaternion of a rotation (the inverse of `fromQuaternion`). */
function toQuaternion(m: M3): Q {
	const tr = m[0] + m[4] + m[8];
	let q: Q;
	if (tr > 0) {
		const s = Math.sqrt(tr + 1) * 2;
		q = [(m[7] - m[5]) / s, (m[2] - m[6]) / s, (m[3] - m[1]) / s, s / 4];
	} else if (m[0] > m[4] && m[0] > m[8]) {
		const s = Math.sqrt(1 + m[0] - m[4] - m[8]) * 2;
		q = [s / 4, (m[1] + m[3]) / s, (m[2] + m[6]) / s, (m[7] - m[5]) / s];
	} else if (m[4] > m[8]) {
		const s = Math.sqrt(1 + m[4] - m[0] - m[8]) * 2;
		q = [(m[1] + m[3]) / s, s / 4, (m[5] + m[7]) / s, (m[2] - m[6]) / s];
	} else {
		const s = Math.sqrt(1 + m[8] - m[0] - m[4]) * 2;
		q = [(m[2] + m[6]) / s, (m[5] + m[7]) / s, s / 4, (m[3] - m[1]) / s];
	}
	const n = Math.hypot(...q) || 1;
	return [q[0] / n, q[1] / n, q[2] / n, q[3] / n];
}

/** From `a` to `b` the short way, at constant speed. */
function slerp(a: Q, b: Q, f: number): Q {
	let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
	const c: Q = d < 0 ? [-b[0], -b[1], -b[2], -b[3]] : [...b];
	d = Math.abs(d);
	if (d > 0.9995) {
		const q = a.map((x, i) => x + (c[i] - x) * f) as Q;
		const n = Math.hypot(...q) || 1;
		return [q[0] / n, q[1] / n, q[2] / n, q[3] / n];
	}
	const th = Math.acos(d);
	const s = Math.sin(th);
	const ka = Math.sin((1 - f) * th) / s;
	const kb = Math.sin(f * th) / s;
	return [
		a[0] * ka + c[0] * kb,
		a[1] * ka + c[1] * kb,
		a[2] * ka + c[2] * kb,
		a[3] * ka + c[3] * kb,
	];
}

const multiply = (a: M3, b: M3): M3 => {
	const r: M3 = [0, 0, 0, 0, 0, 0, 0, 0, 0];
	for (let i = 0; i < 3; i++)
		for (let j = 0; j < 3; j++)
			r[i * 3 + j] = a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j];
	return r;
};

const rotationX = (a: number): M3 => {
	const c = Math.cos(a);
	const s = Math.sin(a);
	return [1, 0, 0, 0, c, -s, 0, s, c];
};

/** The final rotation: the result face head-on (`geometry.faceRotation`), tilted. */
function finalRotation(p: RollPiece, lean: number): Q {
	const m = faceRotation(geometry(dieTypeOf(p) ?? 6), resultFace(p), lean);
	return toQuaternion(multiply(rotationX(TILT_ANGLE), m));
}

/** The light comes from the top left and the front (Y up, Z towards the viewer). */
const LIGHT = (() => {
	const l = [-0.35, 0.55, 1];
	const n = Math.hypot(...l);
	return [l[0] / n, l[1] / n, l[2] / n];
})();

/** What is needed from each face to paint it on each frame. */
type PaintedFace = {
	n: [number, number, number];
	u: [number, number, number];
	w: [number, number, number];
	c: [number, number, number];
};

/**
 * Applies rotation `m` to the faces of a die already mounted in the SVG
 * (`data-cara`): hides those not looking at the player and gives the others
 * their affine transformation and shade.
 */
function paintDie(svg: SVGSVGElement, faces: PaintedFace[], m: M3) {
	const g = (v: number[]) => [
		m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
		m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
		m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
	];
	const groups = svg.querySelectorAll<SVGGElement>("[data-cara]");
	faces.forEach((face, i) => {
		const el = groups[i];
		if (!el) return;
		const n = g(face.n);
		if (n[2] <= 0.02) {
			el.setAttribute("display", "none");
			return;
		}
		const w = g(face.w);
		const u = g(face.u);
		const c = g(face.c);
		// On the face, X goes along `w` and Y (downward, as in SVG) along −`u`; on
		// the screen, Y goes downward and the geometry upward.
		el.setAttribute(
			"transform",
			`matrix(${w[0]},${-w[1]},${-u[0]},${u[1]},${c[0] * SCALE},${-c[1] * SCALE})`,
		);
		el.removeAttribute("display");
		const luminance = Math.max(0, n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2]);
		el.querySelector("[data-luz]")?.setAttribute("fill-opacity", String(0.5 * (1 - luminance)));
	});
}

/** The coin rotated `fi` radians about X (with the tilt already added). */
function paintCoin(svg: SVGSVGElement, fi: number) {
	const cos = Math.cos(fi);
	const dy = (Math.sin(fi) * THICKNESS) / 2;
	const front = cos >= 0;
	const [face, tails, edge, backFace] = ["cara", "cruz", "canto", "trasera"].map((k) =>
		svg.querySelector<SVGElement>(`[data-moneda="${k}"]`),
	);
	// The visible face, with its center moved forward half the thickness; behind, the edge.
	const visible = front ? face : tails;
	const hidden = front ? tails : face;
	const sign = front ? 1 : -1;
	visible?.setAttribute("transform", `matrix(1,0,0,${Math.abs(cos)},0,${sign * dy})`);
	visible?.removeAttribute("display");
	hidden?.setAttribute("display", "none");
	backFace?.setAttribute(
		"transform",
		`matrix(1,0,0,${Math.max(Math.abs(cos), 0.001)},0,${-sign * dy})`,
	);
	const r = COIN / 2;
	edge?.setAttribute("x", String(-r));
	edge?.setAttribute("y", String(-Math.abs(dy)));
	edge?.setAttribute("height", String(Math.abs(dy) * 2));
	// A bit darker the more edge-on it is.
	visible
		?.querySelector("[data-luz]")
		?.setAttribute("fill-opacity", String(0.3 * (1 - Math.abs(cos))));
}

/** A mounted die: all its faces in SVG; `paintDie` places them. */
function CssDie({
	p,
	estilo: style,
	fondo: background,
}: {
	p: RollPiece;
	estilo: DiceStyle;
	fondo: string;
}) {
	const id = useId();
	const t = dieTypeOf(p) ?? 6;
	const g = geometry(t);
	const radius = Math.max(...g.vertices.map((v) => Math.hypot(...v))) * SCALE;
	const ink = { fill: style.numeros, stroke: style.contorno, paintOrder: "stroke" as const };
	return (
		<svg
			className="absolute overflow-visible"
			style={{ left: -radius, top: -radius, width: radius * 2, height: radius * 2 }}
			viewBox={`${-radius} ${-radius} ${radius * 2} ${radius * 2}`}
			opacity={style.acabado === "translucido" && !style.imagen ? 0.88 : undefined}
			aria-hidden
		>
			{g.caras.map((_, i) => {
				const pl = facePlane(g, i);
				const d = pl.radio * 2 * SCALE;
				const points = pl.puntos.map(([x, y]) => `${x * SCALE},${-y * SCALE}`).join(" ");
				// This face's piece of the background, as in the 3D one (`scene3d.ts::dieMesh`): a
				// square centered on the face, with the same scale on both axes, in which the
				// face's radius is 46 % of the side. Stretched to the polygon's box, a custom
				// image came out squashed on the triangles (d4, d8, d20).
				const [fx, fy, fl] = faceSlice(style, i);
				const cell = (pl.radio * SCALE) / 0.46;
				const scale = cell / fl;
				const clipId = `${id}-${i}`;
				let inner: React.ReactNode = null;
				if (p.forma === "planar") {
					const s = symbolValues(g.valores[i]);
					if (s)
						inner = (
							<path
								d={s}
								transform={`translate(${-0.31 * d},${-0.31 * d}) scale(${(0.62 * d) / 100})`}
								strokeWidth={5}
								{...ink}
							/>
						);
				} else if (p.forma === "dado" && t === 4) {
					const corners = d4Corners(g, g.valores, i);
					const size = d * 0.17;
					inner = pl.puntos.map(([x, y], k) => (
						<text
							key={k}
							x={0}
							y={0}
							transform={`translate(${x * SCALE * 0.5},${-y * SCALE * 0.5}) rotate(${(Math.atan2(x, y) * 180) / Math.PI})`}
							fontSize={size}
							strokeWidth={size * 0.16}
							{...ink}
							className="font-bold"
							textAnchor="middle"
							dominantBaseline="central"
						>
							{corners[k]}
						</text>
					));
				} else if (p.forma === "dado") {
					const text = faceText(t, g.valores[i], p.decenas);
					const size =
						d * (t === 10 ? 0.2 : t >= 12 || t === 8 ? 0.26 : 0.34) * (text.length > 2 ? 0.78 : 1);
					inner = (
						<text
							x={0}
							y={0}
							fontSize={size}
							strokeWidth={size * 0.14}
							{...ink}
							className="font-bold"
							textAnchor="middle"
							dominantBaseline="central"
						>
							{text}
						</text>
					);
				}
				return (
					<g key={i} data-cara={i} display="none">
						<clipPath id={clipId}>
							<polygon points={points} />
						</clipPath>
						{/* With a border of the same color: without it gaps would show between faces. */}
						<polygon
							points={points}
							fill={style.color}
							stroke={style.color}
							strokeWidth={1.2}
							strokeLinejoin="round"
						/>
						<image
							href={background}
							x={-cell / 2 - fx * scale}
							y={-cell / 2 - fy * scale}
							width={BACKGROUND_SIZE * scale}
							height={BACKGROUND_SIZE * scale}
							preserveAspectRatio="none"
							clipPath={`url(#${CSS.escape(clipId)})`}
						/>
						<polygon
							data-luz
							points={points}
							fill="#000"
							fillOpacity={0}
							stroke="rgba(0,0,0,.28)"
							strokeWidth={0.8}
							strokeLinejoin="round"
						/>
						{inner}
					</g>
				);
			})}
		</svg>
	);
}

/** The symbol of each planar die face (1 = planeswalk, 6 = chaos). */
const symbolValues = (v: number) => (v === 1 ? PLANESWALK : v === 6 ? CHAOS : null);

/** The coin: two faces and the edge between them; `paintCoin` places it. */
function CssCoin({ estilo: style }: { estilo: DiceStyle }) {
	const id = useId();
	const metal = METALS[style.moneda];
	const r = COIN / 2;
	const shine = `${id}-brillo`;
	const face = (k: "cara" | "cruz", symbol: string) => (
		<g data-moneda={k} display="none">
			<circle r={r} fill={`url(#${CSS.escape(shine)})`} stroke={metal.borde} strokeWidth={3} />
			<circle r={r - 8} fill="none" stroke={metal.borde} strokeOpacity={0.35} strokeWidth={1.5} />
			<path
				d={symbol}
				transform={`translate(${-0.31 * COIN},${-0.31 * COIN}) scale(${(0.62 * COIN) / 100})`}
				fill={metal.simbolo}
				stroke={metal.trazo}
				strokeWidth={5}
				paintOrder="stroke"
			/>
			<circle data-luz r={r} fill="#000" fillOpacity={0} />
		</g>
	);
	return (
		<svg
			className="absolute overflow-visible"
			style={{ left: -r, top: -r, width: COIN, height: COIN }}
			viewBox={`${-r} ${-r} ${COIN} ${COIN}`}
			aria-hidden
		>
			<defs>
				<radialGradient id={shine} cx="40%" cy="35%" r="70%">
					<stop offset="0" stopColor={metal.claro} />
					<stop offset="1" stopColor={metal.oscuro} />
				</radialGradient>
			</defs>
			<ellipse data-moneda="trasera" rx={r} ry={r} fill={metal.oscuro} />
			<rect data-moneda="canto" width={COIN} fill={metal.canto} />
			{face("cara", HEADS)}
			{face("cruz", TAILS)}
		</svg>
	);
}

/**
 * A roll in "light 3D": the pieces come in from below (the roller's side),
 * tumble and stay in the middle of the table.
 */
export function CssDice({
	tirada: roll,
	estilo: style,
	fondo: background,
	alAcabar: onDone,
	sonido: sound = true,
}: {
	tirada: DiceRoll;
	estilo: DiceStyle;
	/** The faces' background (`data:` URL from `textures.backgroundUrl`). */
	fondo: string;
	alAcabar: () => void;
	sonido?: boolean;
}) {
	const stage = useRef<HTMLDivElement>(null);
	const finish = useRef(onDone);
	finish.current = onDone;
	const pieces = useMemo(() => {
		const r = generator(roll.semilla);
		return roll.piezas.map((p, i, all) => {
			const perRow = Math.min(8, all.length);
			const row = Math.floor(i / perRow);
			const col = i % perRow;
			const t = dieTypeOf(p);
			return {
				p,
				fin: {
					x: (col - (perRow - 1) / 2) * 108 + between(r, -12, 12),
					y: row * 108 - 40 + between(r, -12, 12),
				},
				inicio: { x: between(r, -120, 120), y: 340 },
				giros: [randomRotation(r), randomRotation(r), randomRotation(r)] as Q[],
				vueltas: 3 + Math.floor(r() * 3),
				azarSonido: r(),
				final: p.forma === "moneda" ? null : finalRotation(p, between(r, -0.25, 0.25)),
				caras:
					t === null
						? []
						: geometry(t).caras.map((_, k) => {
								const pl = facePlane(geometry(t), k);
								return { n: pl.n, u: pl.u, w: pl.w, c: pl.c } as PaintedFace;
							}),
			};
		});
	}, [roll.piezas, roll.semilla]);

	useEffect(() => {
		const root = stage.current;
		if (!root) return;
		const nodes = pieces.map((_, i) => ({
			lugar: root.querySelector<HTMLElement>(`[data-lugar="${i}"]`),
			sombra: root.querySelector<HTMLElement>(`[data-sombra="${i}"]`),
			svg: root.querySelector<SVGSVGElement>(`[data-lugar="${i}"] svg`),
		}));
		const delay = (i: number) => i * 45;
		const total = DURATION + delay(pieces.length - 1);

		/** Paints each piece at `ms` from the start of the roll. */
		const paint = (ms: number) => {
			pieces.forEach((x, i) => {
				const { lugar: place, sombra: shadow, svg } = nodes[i];
				if (!place || !shadow || !svg) return;
				const time = Math.min(1, Math.max(0, (ms - delay(i)) / DURATION));
				const [k, f] = segmentAt(progressAt(time));
				const px = x.inicio.x + (x.fin.x - x.inicio.x) * mix(KEYFRAME_PATH, k, f);
				const py = x.inicio.y + (x.fin.y - x.inicio.y) * mix(KEYFRAME_PATH, k, f);
				const height = mix(HEIGHTS, k, f);
				place.style.transform = `translate(${px}px,${py - height}px) scale(${1 + height / 260})`;
				shadow.style.transform = `translate(${px + 8}px,${py + 10}px) scale(${1 + height / 120})`;
				shadow.style.opacity = String(0.45 - height / 300);
				if (x.final === null) {
					// The coin spins on its axis and ends up heads or tails.
					const turns =
						(x.vueltas * 360 + (x.p.forma === "moneda" && x.p.cara ? 0 : 180)) *
						mix([0, 0.62, 0.86, 1, 1], k, f);
					paintCoin(svg, (turns * Math.PI) / 180 + TILT_ANGLE);
				} else {
					const keyframes = [...x.giros, x.final, x.final];
					paintDie(svg, x.caras, fromQuaternion(slerp(keyframes[k], keyframes[k + 1], f)));
				}
			});
		};

		paint(0);
		pieces.forEach((x, i) => {
			if (!sound) return;
			const coin = x.p.forma === "moneda";
			if (coin && i === 0) tossCoin();
			for (const [m, force] of BOUNCES) {
				const s = (delay(i) + timeFor(KEYFRAME_TIMES[m]) * DURATION) / 1000;
				if (coin) coinHit(force, s);
				else dieHit(force * (0.8 + 0.4 * x.azarSonido), s);
			}
		});
		let alive = true;
		let frame = 0;
		const startedAt = performance.now();
		const step = (now: number) => {
			if (!alive) return;
			const ms = now - startedAt;
			paint(ms);
			if (ms < total) frame = requestAnimationFrame(step);
			else finish.current();
		};
		frame = requestAnimationFrame(step);
		return () => {
			alive = false;
			cancelAnimationFrame(frame);
		};
	}, [pieces, sound]);

	return (
		<div ref={stage} className="absolute inset-0 flex items-center justify-center">
			{pieces.map((_, i) => (
				<div key={`s${i}`} data-sombra={i} className="absolute size-0 opacity-0">
					<div className="absolute -top-8 -left-10 h-16 w-20 rounded-full bg-black/60 blur-md" />
				</div>
			))}
			{pieces.map((x, i) => (
				<div key={i} data-lugar={i} className="absolute size-0">
					{x.p.forma === "moneda" ? (
						<CssCoin estilo={style} />
					) : (
						<CssDie p={x.p} estilo={style} fondo={background} />
					)}
				</div>
			))}
		</div>
	);
}
