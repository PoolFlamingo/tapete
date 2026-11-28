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
			{ forma: "dado", tipo: 20 },
			{ forma: "dado", tipo: 6 },
			{ forma: "moneda" },
		];
		const a = await simulate(pieces, 1234);
		const b = await simulate(pieces, 1234);
		expect(a.cuadros).toBe(b.cuadros);
		expect(Array.from(a.piezas[0].pos)).toEqual(Array.from(b.piezas[0].pos));
		expect(Array.from(a.piezas[2].rot)).toEqual(Array.from(b.piezas[2].rot));
		expect(a.finales).toEqual(b.finales);
		expect(a.golpes).toEqual(b.golpes);
	});

	it("records the hits of each piece, in order and with a force from 0 to 1", async () => {
		const g = await simulate(
			[{ forma: "dado", tipo: 6 }, { forma: "dado", tipo: 20 }, { forma: "moneda" }],
			99,
		);
		for (const piece of [0, 1, 2]) expect(g.golpes.some((x) => x.pieza === piece)).toBe(true);
		g.golpes.forEach((x, i) => {
			expect(x.fuerza).toBeGreaterThan(0);
			expect(x.fuerza).toBeLessThanOrEqual(1);
			expect(x.cuadro).toBeLessThan(g.cuadros);
			if (i > 0) expect(x.cuadro).toBeGreaterThanOrEqual(g.golpes[i - 1].cuadro);
		});
	});

	it("300 rolls: they stop in time, do not leave the table and the face is the engine's", async () => {
		const r = generator(7);
		for (let i = 0; i < 300; i++) {
			const count = 1 + Math.floor(r() * 4);
			const kinds = Array.from({ length: count }, () => TYPES[Math.floor(r() * TYPES.length)]);
			const g = await simulate(
				kinds.map((kind) => ({ forma: "dado", tipo: kind })),
				Math.floor(r() * 2 ** 32),
			);
			expect(g.cuadros).toBeLessThanOrEqual(4 * HZ);
			kinds.forEach((kind, k) => {
				const p = g.piezas[k].pos;
				const last = p.length / 3 - 1;
				expect(Math.abs(p[last * 3])).toBeLessThanOrEqual(TRAY_WIDTH / 2);
				expect(Math.abs(p[last * 3 + 2])).toBeLessThanOrEqual(TRAY_DEPTH / 2);
				const geo = geometry(kind);
				const q = lastRotation(g.piezas[k].rot);
				const { cara: face } = readFace(geo, (v: V3) => rotate(q, v));
				expect(face).toBe(g.finales[k].cara);
				// The value the engine asks for, on the face that ended up to be read.
				const value = geo.valores[Math.floor(r() * geo.valores.length)];
				expect(withResult(geo, face, value)[face]).toBe(value);
			});
		}
	}, 120_000);
});
