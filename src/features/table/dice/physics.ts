import type * as Rapier from "@dimforge/rapier3d-deterministic-compat";
import { type DieType, geometry, readFace, type V3 } from "./geometry";
import { between, generator, randomRotation, rotate } from "./random";

/**
 * **The physics of a roll** with Rapier (the deterministic build): it is
 * simulated entirely before being shown, recorded frame by frame and then the 3D
 * scene only plays it back. This way it is known which face ended up on top
 * before painting the numbers (`geometry.withResult`).
 *
 * The physics tray is fixed (`TRAY_WIDTH` × `TRAY_DEPTH`, in "dice"), not that
 * of each screen's board: with the same seed the same animation comes out on
 * every machine, and the scene scales it to whatever the board measures.
 */

export const TRAY_WIDTH = 14;
export const TRAY_DEPTH = 9;
/** Frames per second of the simulation (and of the playback). */
export const HZ = 60;
/** At most, 4 s of rolling. */
const MAX_FRAMES = 4 * HZ;
/** Consecutive nearly still frames to consider it stopped. */
const STILL_FRAMES = 12;

export type DicePiece = { forma: "dado"; tipo: DieType } | { forma: "moneda" };

export type Recording = {
	cuadros: number;
	/** Per piece: position (x, y, z) and rotation (x, y, z, w) of each frame. */
	piezas: { pos: Float32Array; rot: Float32Array }[];
	/** Per piece: the face left to be read (dice) or whether side A ended up on top (coins). */
	finales: { cara: number; ladoA: boolean }[];
	/** The collisions, in order: at which frame, which piece and with what force (0–1). For sound. */
	golpes: Impact[];
};

export type Impact = { cuadro: number; pieza: number; fuerza: number };

/** A velocity change larger than this (excluding gravity) is a collision. */
const IMPACT_THRESHOLD = 1.4;
/** The change that sounds at full volume. */
const STRONG_IMPACT = 14;
/** Minimum frames between two hits of the same piece. */
const IMPACT_GAP = 4;

type Engine = typeof Rapier;
let loadedEngine: Promise<Engine> | null = null;

/** Loads Rapier once (it is WebAssembly: it goes in a separate chunk). */
export function loadRapier(): Promise<Engine> {
	loadedEngine ??= import("@dimforge/rapier3d-deterministic-compat").then(async (m) => {
		const r = ((m as unknown as { default?: Engine }).default ?? m) as Engine;
		await r.init();
		return r;
	});
	return loadedEngine;
}

/** Radius and half thickness of the coin. */
export const COIN = { radio: 0.5, grosor: 0.05 };

/** What is read from a piece with this rotation, and whether it rests properly. */
function readPiece(p: DicePiece, rot: Rapier.Rotation) {
	const q = [rot.x, rot.y, rot.z, rot.w];
	if (p.forma === "moneda") {
		const y = rotate(q, [0, 1, 0])[1];
		return { cara: 0, ladoA: y > 0, plana: Math.abs(y) };
	}
	const { cara: face, plana: flat } = readFace(geometry(p.tipo), (v: V3) => rotate(q, v));
	return { cara: face, ladoA: false, plana: flat };
}

/** Simulates the roll of `pieces` with the event's `seed`. */
export async function simulate(pieces: DicePiece[], seed: number): Promise<Recording> {
	const R = await loadRapier();
	const r = generator(seed);
	const world = new R.World({ x: 0, y: -40, z: 0 });
	world.timestep = 1 / HZ;
	try {
		// Floor and invisible walls with the shape of the physics tray.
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

		// They come in from the player's side (bottom, +z), in rows if there are many.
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
			if (!shape) throw new Error("shape");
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
				// What changed the velocity apart from gravity: a collision.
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
			// Stopped: if any ended up on edge, a little nudge (up to three times).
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
