import { describe, expect, it } from "vitest";
import {
	center,
	cornerAngles,
	type DieType,
	d4Corners,
	diceForRoll,
	dot,
	facePlane,
	faceRotation,
	faceText,
	geometry,
	type M3,
	readFace,
	subtract,
	type V3,
	withResult,
} from "../geometry";

const TYPES: DieType[] = [4, 6, 8, 10, 12, 20];
const SIDES: Record<DieType, number> = { 4: 3, 6: 4, 8: 3, 10: 4, 12: 5, 20: 3 };

describe("dice geometry", () => {
	it.each(TYPES)("d%i: faces, sides, normals outward and flat", (kind) => {
		const g = geometry(kind);
		expect(g.caras).toHaveLength(kind);
		expect(g.normales).toHaveLength(kind);
		for (const [i, face] of g.caras.entries()) {
			expect(face).toHaveLength(SIDES[kind]);
			const n = g.normales[i];
			expect(dot(n, n)).toBeCloseTo(1, 6);
			// Outward: the center of the face is on the side of the normal.
			expect(dot(center(g, i), n)).toBeGreaterThan(0.1);
			// Flat: all vertices at the same distance from the plane.
			const d0 = dot(g.vertices[face[0]], n);
			for (const v of face) expect(dot(g.vertices[v], n)).toBeCloseTo(d0, 5);
		}
		// Convex: no vertex outside any face.
		for (const [i, face] of g.caras.entries()) {
			const d0 = dot(g.vertices[face[0]], g.normales[i]);
			for (const v of g.vertices) expect(dot(v, g.normales[i])).toBeLessThanOrEqual(d0 + 1e-6);
		}
	});

	it.each([
		6, 8, 12, 20,
	] as DieType[])("d%i: numbers from 1 to n and opposites adding up to n + 1", (kind) => {
		const g = geometry(kind);
		expect([...g.valores].sort((a, b) => a - b)).toEqual(
			Array.from({ length: kind }, (_, i) => i + 1),
		);
		for (const [i, n] of g.normales.entries()) {
			const op = g.normales.findIndex((m) => dot(m, n) < -0.999);
			expect(g.valores[i] + g.valores[op]).toBe(kind + 1);
		}
	});

	it("d10: from 0 to 9, opposites adding up to 9", () => {
		const g = geometry(10);
		expect([...g.valores].sort((a, b) => a - b)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
		for (const [i, n] of g.normales.entries()) {
			const op = g.normales.findIndex((m) => dot(m, n) < -0.999);
			expect(g.valores[i] + g.valores[op]).toBe(9);
		}
	});

	it("the face read and the swapping of numbers", () => {
		const g = geometry(20);
		const still = (v: V3) => v;
		const { cara: face, plana: flat } = readFace(g, still);
		expect(flat).toBeGreaterThan(0.7);
		const values = withResult(g, face, 17);
		expect(values[face]).toBe(17);
		expect([...values].sort((a, b) => a - b)).toEqual([...g.valores].sort((a, b) => a - b));
	});

	it("the d4 is read from the bottom face and its corners say that number", () => {
		const g = geometry(4);
		// Rotated so that vertex 0 points up: the bottom face is the one that lacks it.
		const v0 = g.vertices[0];
		const n = Math.sqrt(dot(v0, v0));
		const axis = subtract([0, 1, 0], [v0[0] / n, v0[1] / n, v0[2] / n]);
		// Householder reflection taking v0 to +Y (fine for reading a face).
		const k = dot(axis, axis);
		const mirror = (v: V3): V3 => {
			const d = (2 * dot(v, axis)) / k;
			return [v[0] - axis[0] * d, v[1] - axis[1] * d, v[2] - axis[2] * d];
		};
		const { cara: face } = readFace(g, mirror);
		expect(g.caras[face]).not.toContain(0);
		const values = withResult(g, face, 3);
		for (const [i, c] of g.caras.entries()) {
			if (i === face) continue;
			const corners = d4Corners(g, values, i);
			expect(corners[c.indexOf(0)]).toBe(3);
		}
	});

	it("the d100 is two d10", () => {
		expect(diceForRoll(100, 37)).toEqual([
			{ tipo: 10, valor: 3, decenas: true },
			{ tipo: 10, valor: 7 },
		]);
		expect(diceForRoll(100, 100)).toEqual([
			{ tipo: 10, valor: 0, decenas: true },
			{ tipo: 10, valor: 0 },
		]);
		expect(diceForRoll(10, 10)).toEqual([{ tipo: 10, valor: 0 }]);
		expect(diceForRoll(20, 20)).toEqual([{ tipo: 20, valor: 20 }]);
	});
});

describe("the plane of each face", () => {
	it("does not come out mirrored: the vertices go counterclockwise", async () => {
		const { facePlane } = await import("../geometry");
		for (const kind of TYPES) {
			const g = geometry(kind);
			for (let i = 0; i < g.caras.length; i++) {
				const { puntos: points } = facePlane(g, i);
				// Signed area (shoelace formula): positive = counterclockwise with y pointing up.
				let area = 0;
				points.forEach(([x, y], k) => {
					const [x2, y2] = points[(k + 1) % points.length];
					area += x * y2 - x2 * y;
				});
				expect(area).toBeGreaterThan(0);
			}
		}
	});
});

describe("d4: the corners", () => {
	it("each number faces its vertex (the corners go counterclockwise)", () => {
		const g = geometry(4);
		const rejoin = 2 * Math.PI;
		const modulo = (a: number) => ((a % rejoin) + rejoin) % rejoin;
		for (let i = 0; i < 4; i++) {
			const { puntos: points } = facePlane(g, i);
			const angles = cornerAngles(points);
			expect(angles[0]).toBe(0);
			// The second corner is 120° before the first, not after.
			expect(modulo(angles[1])).toBeCloseTo(modulo(-rejoin / 3), 5);
			expect(modulo(angles[2])).toBeCloseTo(modulo(rejoin / 3), 5);
			const [x0, y0] = points[0];
			points.forEach(([x, y], k) => {
				expect(modulo(Math.atan2(x0, y0) + angles[k])).toBeCloseTo(modulo(Math.atan2(x, y)), 5);
			});
		}
	});
});

const apply = (m: M3, v: V3): V3 => [
	m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
	m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
	m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
];

describe("the final pose of the dice in CSS 3D", () => {
	it.each(TYPES)("d%i: the face is seen head-on, upright and not mirrored", (kind) => {
		const g = geometry(kind);
		const sign = kind === 4 ? -1 : 1;
		g.caras.forEach((_, i) => {
			const m = faceRotation(g, i, 0);
			// It is a rotation (not a mirror): determinant 1.
			const det =
				m[0] * (m[4] * m[8] - m[5] * m[7]) -
				m[1] * (m[3] * m[8] - m[5] * m[6]) +
				m[2] * (m[3] * m[7] - m[4] * m[6]);
			expect(det).toBeCloseTo(1, 5);
			// The face's normal looks at the viewer (the opposite on the d4, which is read from below)…
			const n = apply(m, g.normales[i]);
			expect(n[0]).toBeCloseTo(0, 5);
			expect(n[1]).toBeCloseTo(0, 5);
			expect(n[2]).toBeCloseTo(sign, 5);
			// …and its "up" stays upward (the numbers come out upright).
			const { u } = facePlane(g, i);
			const top = apply(m, u);
			expect(top[0]).toBeCloseTo(0, 5);
			expect(top[1]).toBeCloseTo(1, 5);
		});
	});

	it("d4: the viewer sees the tip opposite the result face, with the result number", () => {
		const g = geometry(4);
		for (let face = 0; face < 4; face++) {
			const m = faceRotation(g, face, 0);
			// The vertex facing the viewer (the one with the largest z) is the one that does not touch that face.
			const z = g.vertices.map((v) => apply(m, v)[2]);
			const tip = z.indexOf(Math.max(...z));
			expect(g.caras[face]).not.toContain(tip);
			// And on the three faces around it, it carries the bottom face's number.
			const result = g.valores[face];
			g.caras.forEach((vs, i) => {
				if (!vs.includes(tip)) return;
				expect(d4Corners(g, g.valores, i)[vs.indexOf(tip)]).toBe(result);
			});
		}
	});
});

describe("the dice numbers", () => {
	it("the d100 is two d10 (tens and units) and 100 is «00» and «0»", () => {
		expect(diceForRoll(100, 100)).toEqual([
			{ tipo: 10, valor: 0, decenas: true },
			{ tipo: 10, valor: 0 },
		]);
		expect(diceForRoll(100, 47)).toEqual([
			{ tipo: 10, valor: 4, decenas: true },
			{ tipo: 10, valor: 7 },
		]);
		expect(diceForRoll(10, 10)).toEqual([{ tipo: 10, valor: 0 }]);
	});

	it.each(
		TYPES,
	)("d%i: each number appears once and the result is read on the chosen face", (kind) => {
		const g = geometry(kind);
		const expected =
			kind === 10 ? [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] : Array.from({ length: kind }, (_, i) => i + 1);
		expect([...g.valores].sort((a, b) => a - b)).toEqual(expected);
		for (const value of expected) {
			for (let face = 0; face < kind; face++) {
				const v = withResult(g, face, value);
				expect(v[face]).toBe(value);
				expect([...v].sort((a, b) => a - b)).toEqual(expected);
			}
		}
	});
});

describe("faceText", () => {
	it("6 and 9 carry a dot from the d8 up, and so do the tens' 60 and 90", () => {
		expect(faceText(6, 6)).toBe("6");
		expect(faceText(8, 6)).toBe("6.");
		expect(faceText(20, 9)).toBe("9.");
		expect(faceText(20, 12)).toBe("12");
		expect(faceText(10, 6, true)).toBe("60.");
		expect(faceText(10, 9, true)).toBe("90.");
		expect(faceText(10, 0, true)).toBe("00");
		expect(faceText(10, 4, true)).toBe("40");
	});
});
