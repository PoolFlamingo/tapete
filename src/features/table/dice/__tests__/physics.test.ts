import { describe, expect, it } from "vitest";
import { type DieType, geometry, readFace, type V3, withResult } from "../geometry";
import { type DicePiece, HZ, simulate, TRAY_DEPTH, TRAY_WIDTH } from "../physics";
import { generator, rotate } from "../random";

const TYPES: DieType[] = [4, 6, 8, 10, 12, 20];

/** The face read at the end of the recording, looking at the last frame. */
function lastRotation(rot: Float32Array): number[] {
	const n = rot.length / 4 - 1;
	return [rot[n * 4], rot[n * 4 + 1], rot[n * 4 + 2], rot[n * 4 + 3]];
}

describe("dice physics (deterministic Rapier)", () => {
	it("the same seed gives the same animation", async () => {
		const pieces: DicePiece[] = [
			{ shape: "dado", kind: 20 },
			{ shape: "dado", kind: 6 },
			{ shape: "moneda" },
		];
		const a = await simulate(pieces, 1234);
		const b = await simulate(pieces, 1234);
		expect(a.frames).toBe(b.frames);
		expect(Array.from(a.pieces[0].pos)).toEqual(Array.from(b.pieces[0].pos));
		expect(Array.from(a.pieces[2].rot)).toEqual(Array.from(b.pieces[2].rot));
		expect(a.finales).toEqual(b.finales);
		expect(a.hits).toEqual(b.hits);
	});

	it("records the hits of each piece, in order and with a force from 0 to 1", async () => {
		const g = await simulate(
			[{ shape: "dado", kind: 6 }, { shape: "dado", kind: 20 }, { shape: "moneda" }],
			99,
		);
		for (const piece of [0, 1, 2]) expect(g.hits.some((x) => x.piece === piece)).toBe(true);
		g.hits.forEach((x, i) => {
			expect(x.power).toBeGreaterThan(0);
			expect(x.power).toBeLessThanOrEqual(1);
			expect(x.frame).toBeLessThan(g.frames);
			if (i > 0) expect(x.frame).toBeGreaterThanOrEqual(g.hits[i - 1].frame);
		});
	});

	it("300 rolls: they stop in time, do not leave the table and the face is the engine's", async () => {
		const r = generator(7);
		for (let i = 0; i < 300; i++) {
			const count = 1 + Math.floor(r() * 4);
			const kinds = Array.from({ length: count }, () => TYPES[Math.floor(r() * TYPES.length)]);
			const g = await simulate(
				kinds.map((kind) => ({ shape: "dado", kind: kind })),
				Math.floor(r() * 2 ** 32),
			);
			expect(g.frames).toBeLessThanOrEqual(4 * HZ);
			kinds.forEach((kind, k) => {
				const p = g.pieces[k].pos;
				const last = p.length / 3 - 1;
				expect(Math.abs(p[last * 3])).toBeLessThanOrEqual(TRAY_WIDTH / 2);
				expect(Math.abs(p[last * 3 + 2])).toBeLessThanOrEqual(TRAY_DEPTH / 2);
				const geo = geometry(kind);
				const q = lastRotation(g.pieces[k].rot);
				const { face } = readFace(geo, (v: V3) => rotate(q, v));
				expect(face).toBe(g.finales[k].face);
				// The value the engine asks for, on the face that ended up to be read.
				const value = geo.values[Math.floor(r() * geo.values.length)];
				expect(withResult(geo, face, value)[face]).toBe(value);
			});
		}
	}, 120_000);
});
