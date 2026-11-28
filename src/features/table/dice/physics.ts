import type * as Rapier from "@dimforge/rapier3d-deterministic-compat";
import { type DieType, geometry, readFace, type V3 } from "./geometry";
import { between, generator, randomRotation, rotate } from "./random";

/**
 * **La física de una tirada** con Rapier (el build determinista): se simula
 * entera antes de enseñarla, se graba cuadro a cuadro y luego la escena 3D
 * solo la reproduce. Así se sabe qué cara quedó arriba antes de pintar los
 * números (`geometria.conResultado`).
 *
 * La mesa de la física es fija (`ANCHO` × `FONDO`, en «dados»), no la del
 * tablero de cada pantalla: con la misma semilla sale la misma animación en
 * todos los equipos, y la escena la escala a lo que mida el tablero.
 */

export const TRAY_WIDTH = 14;
export const TRAY_DEPTH = 9;
/** Cuadros por segundo de la simulación (y de la reproducción). */
export const HZ = 60;
/** Como mucho, 4 s de tirada. */
const MAX_FRAMES = 4 * HZ;
/** Cuadros seguidos casi quietos para darla por parada. */
const STILL_FRAMES = 12;

export type DicePiece = { forma: "dado"; tipo: DieType } | { forma: "moneda" };

export type Recording = {
	cuadros: number;
	/** Por pieza: posición (x, y, z) y giro (x, y, z, w) de cada cuadro. */
	piezas: { pos: Float32Array; rot: Float32Array }[];
	/** Por pieza: la cara que quedó para leer (dados) o si quedó arriba el lado A (monedas). */
	finales: { cara: number; ladoA: boolean }[];
	/** Los choques, en orden: en qué cuadro, qué pieza y con qué fuerza (0–1). Para el sonido. */
	golpes: Impact[];
};

export type Impact = { cuadro: number; pieza: number; fuerza: number };

/** Un cambio de velocidad mayor que este (sin la gravedad) es un choque. */
const IMPACT_THRESHOLD = 1.4;
/** El cambio que suena a todo volumen. */
const STRONG_IMPACT = 14;
/** Cuadros mínimos entre dos golpes de la misma pieza. */
const IMPACT_GAP = 4;

type Engine = typeof Rapier;
let loadedEngine: Promise<Engine> | null = null;

/** Carga Rapier una vez (es WebAssembly: va en un trozo aparte). */
export function loadRapier(): Promise<Engine> {
	loadedEngine ??= import("@dimforge/rapier3d-deterministic-compat").then(async (m) => {
		const r = ((m as unknown as { default?: Engine }).default ?? m) as Engine;
		await r.init();
		return r;
	});
	return loadedEngine;
}

/** Radio y medio grosor de la moneda. */
export const COIN = { radio: 0.5, grosor: 0.05 };

/** Lo que se lee de una pieza con este giro, y si está bien apoyada. */
function readPiece(p: DicePiece, rot: Rapier.Rotation) {
	const q = [rot.x, rot.y, rot.z, rot.w];
	if (p.forma === "moneda") {
		const y = rotate(q, [0, 1, 0])[1];
		return { cara: 0, ladoA: y > 0, plana: Math.abs(y) };
	}
	const { cara: face, plana: flat } = readFace(geometry(p.tipo), (v: V3) => rotate(q, v));
	return { cara: face, ladoA: false, plana: flat };
}

/** Simula la tirada de `piezas` con la `semilla` del evento. */
export async function simulate(pieces: DicePiece[], seed: number): Promise<Recording> {
	const R = await loadRapier();
	const r = generator(seed);
	const world = new R.World({ x: 0, y: -40, z: 0 });
	world.timestep = 1 / HZ;
	try {
		// Suelo y paredes invisibles con la forma de la mesa de la física.
		const floor = (x: number, y: number, z: number, hx: number, hy: number, hz: number) =>
			world.createCollider(
				R.ColliderDesc.cuboid(hx, hy, hz)
					.setTranslation(x, y, z)
					.setFriction(0.6)
					.setRestitution(0.3),
			);
		floor(0, -0.5, 0, TRAY_WIDTH / 2 + 1, 0.5, TRAY_DEPTH / 2 + 1);
		floor(-TRAY_WIDTH / 2 - 0.5, 3, 0, 0.5, 4, TRAY_DEPTH / 2 + 1);
		floor(TRAY_WIDTH / 2 + 0.5, 3, 0, 0.5, 4, TRAY_DEPTH / 2 + 1);
		floor(0, 3, -TRAY_DEPTH / 2 - 0.5, TRAY_WIDTH / 2 + 1, 4, 0.5);
		floor(0, 3, TRAY_DEPTH / 2 + 0.5, TRAY_WIDTH / 2 + 1, 4, 0.5);

		// Entran desde el lado del jugador (abajo, +z), en filas si son muchas.
		const perRow = 8;
		const bodies = pieces.map((p, i) => {
			const row = Math.floor(i / perRow);
			const col = i % perRow;
			const inRow = Math.min(perRow, pieces.length - row * perRow);
			const x = (col - (inRow - 1) / 2) * 1.3 + between(r, -0.3, 0.3);
			const [qx, qy, qz, qw] = randomRotation(r);
			const body = world.createRigidBody(
				R.RigidBodyDesc.dynamic()
					.setTranslation(x, 1.2 + row * 1.2 + between(r, 0, 0.5), TRAY_DEPTH / 2 - 1)
					.setRotation({ x: qx, y: qy, z: qz, w: qw })
					.setLinvel(between(r, -1.5, 1.5), between(r, 2, 4), -between(r, 3, 5))
					.setAngvel({ x: between(r, -18, 18), y: between(r, -18, 18), z: between(r, -18, 18) })
					.setLinearDamping(0.5)
					.setAngularDamping(0.6)
					.setCcdEnabled(true),
			);
			const shape =
				p.forma === "moneda"
					? R.ColliderDesc.cylinder(COIN.grosor, COIN.radio)
					: R.ColliderDesc.convexHull(new Float32Array(geometry(p.tipo).vertices.flat()));
			if (!shape) throw new Error("forma");
			world.createCollider(shape.setDensity(1).setFriction(0.5).setRestitution(0.35), body);
			return body;
		});

		const pos = pieces.map(() => new Float32Array(MAX_FRAMES * 3));
		const rot = pieces.map(() => new Float32Array(MAX_FRAMES * 4));
		let stillFrames = 0;
		let nudges = 0;
		let n = 0;
		const impacts: Impact[] = [];
		const lastImpact = pieces.map(() => -IMPACT_GAP);
		for (; n < MAX_FRAMES; n++) {
			const before = bodies.map((c) => c.linvel());
			world.step();
			let still = true;
			bodies.forEach((c, i) => {
				// Lo que cambió la velocidad aparte de la gravedad: un choque.
				const v0 = before[i];
				const v1 = c.linvel();
				const dv = Math.hypot(v1.x - v0.x, v1.y - v0.y + 40 / HZ, v1.z - v0.z);
				if (dv > IMPACT_THRESHOLD && n - lastImpact[i] >= IMPACT_GAP) {
					lastImpact[i] = n;
					impacts.push({ cuadro: n, pieza: i, fuerza: Math.min(1, dv / STRONG_IMPACT) });
				}
				const t = c.translation();
				const q = c.rotation();
				pos[i].set([t.x, t.y, t.z], n * 3);
				rot[i].set([q.x, q.y, q.z, q.w], n * 4);
				const v = c.linvel();
				const w = c.angvel();
				if (v.x * v.x + v.y * v.y + v.z * v.z > 0.01 || w.x * w.x + w.y * w.y + w.z * w.z > 0.02) {
					still = false;
				}
			});
			stillFrames = still ? stillFrames + 1 : 0;
			if (stillFrames < STILL_FRAMES) continue;
			// Parados: si alguno quedó de canto, un empujoncito (hasta tres veces).
			const crooked = bodies.filter((c, i) => readPiece(pieces[i], c.rotation()).plana < 0.94);
			if (crooked.length === 0 || nudges >= 3) {
				n++;
				break;
			}
			nudges++;
			stillFrames = 0;
			for (const c of crooked) {
				c.applyImpulse({ x: between(r, -0.3, 0.3), y: 1.2, z: between(r, -0.3, 0.3) }, true);
				c.applyTorqueImpulse({ x: between(r, -0.1, 0.1), y: 0, z: between(r, -0.1, 0.1) }, true);
			}
		}
		const frames = Math.min(n, MAX_FRAMES);
		return {
			cuadros: frames,
			piezas: pieces.map((_, i) => ({
				pos: pos[i].slice(0, frames * 3),
				rot: rot[i].slice(0, frames * 4),
			})),
			finales: bodies.map((c, i) => {
				const l = readPiece(pieces[i], c.rotation());
				return { cara: l.cara, ladoA: l.ladoA };
			}),
			golpes: impacts.filter((g) => g.cuadro < frames),
		};
	} finally {
		world.free();
	}
}
