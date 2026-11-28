/**
 * **The dice geometry**, pure (without three or the DOM): vertices, faces,
 * normals and each face's number. It is used by the three dice levels (three.js
 * with physics, CSS 3D and 2D) and by the physics.
 *
 * The engine (Rust) decides the result before rolling. The physics only says
 * which face ended up on top; then the **face numbers are swapped** so that it
 * carries the engine's (`withResult`). This way every screen shows the same
 * number even if the physics bounces somewhat differently.
 *
 * No `Math.sin`/`Math.cos` in what decides the roll (the seeds and the pushes,
 * in `random.ts`): the geometries do use them, but they give the same everywhere
 * because they only depend on constants.
 */

export type V3 = [number, number, number];

/** The dice that are painted (the d100 is two d10: tens and units). */
export type DieType = 4 | 6 | 8 | 10 | 12 | 20;

export type Geometry = {
	tipo: DieType;
	vertices: V3[];
	/** Indices of each face's vertices, counterclockwise as seen from outside. */
	caras: number[][];
	/** Each face's normal, outward and of unit length. */
	normales: V3[];
	/** Each face's number (on the d4, that of the face that ends up at the **bottom**). */
	valores: number[];
};

const PHI = (1 + Math.sqrt(5)) / 2;

export const subtract = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const sum = (a: V3, b: V3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const scale = (a: V3, k: number): V3 => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: V3, b: V3): V3 => [
	a[1] * b[2] - a[2] * b[1],
	a[2] * b[0] - a[0] * b[2],
	a[0] * b[1] - a[1] * b[0],
];
export const length = (a: V3) => Math.sqrt(dot(a, a));
export const normalize = (a: V3): V3 => scale(a, 1 / (length(a) || 1));

/** The center of a face. */
export function center(g: Geometry, face: number): V3 {
	const vs = g.caras[face].map((i) => g.vertices[i]);
	return scale(vs.reduce(sum, [0, 0, 0] as V3), 1 / vs.length);
}

/** Sorts a face's vertices counterclockwise around its normal. */
function sortFace(vertices: V3[], idx: number[], n: V3): number[] {
	const c = scale(idx.map((i) => vertices[i]).reduce(sum, [0, 0, 0] as V3), 1 / idx.length);
	const u = normalize(subtract(vertices[idx[0]], c));
	const v = cross(n, u);
	return [...idx].sort((a, b) => {
		const pa = subtract(vertices[a], c);
		const pb = subtract(vertices[b], c);
		return Math.atan2(dot(pa, v), dot(pa, u)) - Math.atan2(dot(pb, v), dot(pb, u));
	});
}

/** A polyhedron of a regular die: each face, the vertices furthest in its direction. */
function polyhedron(kind: DieType, vertices: V3[], directions: V3[]): Geometry {
	const normals = directions.map(normalize);
	const faces = normals.map((n) => {
		const d = vertices.map((v) => dot(v, n));
		const max = Math.max(...d);
		const idx = d.flatMap((x, i) => (Math.abs(x - max) < 1e-6 ? [i] : []));
		return sortFace(vertices, idx, n);
	});
	return {
		tipo: kind,
		vertices: scaleVertices(vertices),
		caras: faces,
		normales: normals,
		valores: numberFaces(normals),
	};
}

/** All dice the same size: the furthest vertex, at 0.62 from the center. */
function scaleVertices(vertices: V3[]): V3[] {
	const r = Math.max(...vertices.map(length));
	return vertices.map((v) => scale(v, 0.62 / r));
}

/**
 * The numbers, as on real dice: opposite faces add up to `n + 1`. Without an
 * opposite face (the d4), in order.
 */
function numberFaces(normals: V3[]): number[] {
	const n = normals.length;
	const values = new Array<number>(n).fill(0);
	let next = 1;
	for (let i = 0; i < n; i++) {
		if (values[i]) continue;
		const op = normals.findIndex((m, j) => j !== i && !values[j] && dot(m, normals[i]) < -0.999);
		values[i] = next;
		if (op >= 0) values[op] = n + 1 - next;
		next++;
	}
	return values;
}

function d4(): Geometry {
	const v: V3[] = [
		[1, 1, 1],
		[-1, -1, 1],
		[-1, 1, -1],
		[1, -1, -1],
	];
	// Each face looks to the side opposite its opposite vertex.
	return polyhedron(
		4,
		v,
		v.map((x) => scale(x, -1)),
	);
}

function d6(): Geometry {
	const v: V3[] = [];
	for (const x of [-1, 1]) for (const y of [-1, 1]) for (const z of [-1, 1]) v.push([x, y, z]);
	return polyhedron(6, v, [
		[1, 0, 0],
		[-1, 0, 0],
		[0, 1, 0],
		[0, -1, 0],
		[0, 0, 1],
		[0, 0, -1],
	]);
}

function d8(): Geometry {
	const v: V3[] = [
		[1, 0, 0],
		[-1, 0, 0],
		[0, 1, 0],
		[0, -1, 0],
		[0, 0, 1],
		[0, 0, -1],
	];
	const dirs: V3[] = [];
	for (const x of [-1, 1]) for (const y of [-1, 1]) for (const z of [-1, 1]) dirs.push([x, y, z]);
	return polyhedron(8, v, dirs);
}

function icosahedron(): V3[] {
	const v: V3[] = [];
	for (const a of [-1, 1])
		for (const b of [-PHI, PHI]) {
			v.push([0, a, b]);
			v.push([a, b, 0]);
			v.push([b, 0, a]);
		}
	return v;
}

function dodecahedron(): V3[] {
	const v: V3[] = [];
	for (const x of [-1, 1]) for (const y of [-1, 1]) for (const z of [-1, 1]) v.push([x, y, z]);
	for (const a of [-1 / PHI, 1 / PHI])
		for (const b of [-PHI, PHI]) {
			v.push([0, a, b]);
			v.push([a, b, 0]);
			v.push([b, 0, a]);
		}
	return v;
}

/**
 * The d12 and the d20 are duals: the faces of one look at the vertices of the
 * other, with the coordinates in whatever order applies (all six are tried).
 */
function dual(kind: DieType, vertices: V3[], other: V3[], sides: number): Geometry {
	const rotations = [
		(v: V3): V3 => v,
		(v: V3): V3 => [v[1], v[2], v[0]],
		(v: V3): V3 => [v[2], v[0], v[1]],
		(v: V3): V3 => [v[0], v[2], v[1]],
		(v: V3): V3 => [v[2], v[1], v[0]],
		(v: V3): V3 => [v[1], v[0], v[2]],
	];
	for (const rotate of rotations) {
		const g = polyhedron(kind, vertices, other.map(rotate));
		if (g.caras.every((c) => c.length === sides)) return g;
	}
	return polyhedron(kind, vertices, other);
}
const d12 = (): Geometry => dual(12, dodecahedron(), icosahedron(), 5);
const d20 = (): Geometry => dual(20, icosahedron(), dodecahedron(), 3);

/**
 * The d10: pentagonal trapezohedron. Ten vertices on a ring, alternating up and
 * down (`b`), and two tips at height `h`. For each kite to be flat,
 * `h = b (1 + cos 36°) / (1 − cos 36°)`.
 */
function d10(): Geometry {
	const cos36 = Math.cos(Math.PI / 5);
	const b = 0.105;
	const h = (b * (1 + cos36)) / (1 - cos36);
	const ring: V3[] = Array.from({ length: 10 }, (_, k) => {
		const a = (k * Math.PI) / 5;
		return [Math.cos(a), k % 2 === 0 ? b : -b, Math.sin(a)];
	});
	const vertices: V3[] = [...ring, [0, h, 0], [0, -h, 0]];
	const top = 10;
	const bottom = 11;
	const faces: number[][] = [];
	for (let i = 0; i < 5; i++) {
		faces.push([top, (2 * i) % 10, (2 * i + 1) % 10, (2 * i + 2) % 10]);
		faces.push([bottom, (2 * i + 1) % 10, (2 * i + 2) % 10, (2 * i + 3) % 10]);
	}
	const normals = faces.map((face) => {
		const [p0, p1, p2] = face.map((i) => vertices[i]);
		let n = normalize(cross(subtract(p1, p0), subtract(p2, p0)));
		const centroid = scale(
			face.map((i) => vertices[i]).reduce(sum, [0, 0, 0] as V3),
			1 / face.length,
		);
		if (dot(n, centroid) < 0) n = scale(n, -1);
		return n;
	});
	const sorted = faces.map((face, i) => sortFace(vertices, face, normals[i]));
	// 0–9: opposite faces add up to 9 (like real ones).
	const values = numberFaces(normals).map((v) => v - 1);
	return {
		tipo: 10,
		vertices: scaleVertices(vertices),
		caras: sorted,
		normales: normals,
		valores: values,
	};
}

const BUILT = new Map<DieType, Geometry>();

/** A die's geometry (the same every time: not to be touched). */
export function geometry(kind: DieType): Geometry {
	let g = BUILT.get(kind);
	if (!g) {
		g = { 4: d4, 6: d6, 8: d8, 10: d10, 12: d12, 20: d20 }[kind]();
		BUILT.set(kind, g);
	}
	return g;
}

/** The d4 is read from the bottom face; the others, from the top one. */
export const isReadAtBottom = (kind: DieType) => kind === 4;

/**
 * The face that is read with the die rotated by `rotate` (from local to world):
 * the one facing up the most (+Y), or down on the d4. Also returns how much it
 * faces (1 = flat; below 0.9, the die ended up on edge).
 */
export function readFace(g: Geometry, rotate: (v: V3) => V3): { cara: number; plana: number } {
	let best = 0;
	let y = Number.NEGATIVE_INFINITY;
	const sign = isReadAtBottom(g.tipo) ? -1 : 1;
	g.normales.forEach((n, i) => {
		const yy = rotate(n)[1] * sign;
		if (yy > y) {
			y = yy;
			best = i;
		}
	});
	return { cara: best, plana: y };
}

/**
 * The numbers the die has to be painted with so that `face` (the one that ended
 * up on top) shows `value`: it is swapped with the face that had it.
 */
export function withResult(g: Geometry, face: number, value: number): number[] {
	const values = [...g.valores];
	const holderIndex = values.indexOf(value);
	if (holderIndex < 0 || holderIndex === face) return values;
	[values[face], values[holderIndex]] = [values[holderIndex], values[face]];
	return values;
}

/**
 * On the d4, the number of each corner of a face: that of the face opposite that
 * vertex (the one that ends up at the bottom when the vertex points up).
 */
export function d4Corners(g: Geometry, values: number[], face: number): number[] {
	return g.caras[face].map((v) => {
		const opposite = g.caras.findIndex((c) => !c.includes(v));
		return values[opposite] ?? 0;
	});
}

/**
 * The angle of each corner of a d4 face, in radians and clockwise from "up",
 * counting from the first corner (which stays at 0). It is taken from the face's
 * points: its vertices go counterclockwise, so each corner is 120° **before**
 * the previous one, not after.
 */
export function cornerAngles(points: [number, number][]): number[] {
	const [x0, y0] = points[0];
	const base = Math.atan2(x0, y0);
	return points.map(([x, y]) => Math.atan2(x, y) - base);
}

/** A 3×3 matrix by rows. */
export type M3 = [number, number, number, number, number, number, number, number, number];

/**
 * The rotation that leaves face `face` **head-on** to the viewer (+z) with its
 * "up" pointing up (+y), with `lean` radians of rotation about the view. It is
 * the final pose of the CSS 3D dice. The d4 is read from the bottom face: it is
 * turned around, so that the viewer sees the tip opposite that face (with its
 * number repeated on the three faces around it).
 */
export function faceRotation(g: Geometry, face: number, lean: number): M3 {
	const { w, u, n } = facePlane(g, face);
	const s = isReadAtBottom(g.tipo) ? -1 : 1;
	const base: M3 = [s * w[0], s * w[1], s * w[2], u[0], u[1], u[2], s * n[0], s * n[1], s * n[2]];
	const c = Math.cos(lean);
	const sine = Math.sin(lean);
	const rz: M3 = [c, -sine, 0, sine, c, 0, 0, 0, 1];
	const r: M3 = [0, 0, 0, 0, 0, 0, 0, 0, 0];
	for (let i = 0; i < 3; i++)
		for (let j = 0; j < 3; j++)
			r[i * 3 + j] =
				rz[i * 3] * base[j] + rz[i * 3 + 1] * base[3 + j] + rz[i * 3 + 2] * base[6 + j];
	return r;
}

/** What is written on a face (the tens d10 carries "00", "10"…). */
export function faceText(kind: DieType, value: number, tens = false): string {
	// 6 and 9 carry a dot, as on real dice, so as not to confuse them
	// (also the tens d10's 60 and 90).
	const dot = (value === 6 || value === 9) && (tens || kind >= 8) ? "." : "";
	return tens ? `${value}0${dot}` : `${value}${dot}`;
}

/** The dice painted for a roll of `faces` with `value` (the d100, two d10). */
export function diceForRoll(
	faces: number,
	value: number,
): { tipo: DieType; valor: number; decenas?: boolean }[] {
	if (faces === 100) {
		// 100 = "00" and "0"; otherwise, tens and units.
		const v = value % 100;
		return [
			{ tipo: 10, valor: Math.floor(v / 10), decenas: true },
			{ tipo: 10, valor: v % 10 },
		];
	}
	if (faces === 10) return [{ tipo: 10, valor: value % 10 }];
	const kind = ([4, 6, 8, 12, 20] as const).find((t) => t === faces);
	// A die without a model (d3, d2…): a d6 is painted with the engine's number.
	return [{ tipo: kind ?? 6, valor: kind ? value : Math.min(6, Math.max(1, value)) }];
}

/**
 * A face in its own plane: the center `c`, the axes `u` (towards the middle of
 * the first edge: the number's "up") and `w` (`u × n`, "right") and its vertices
 * in those coordinates, with `radio` the furthest one.
 */
export function facePlane(g: Geometry, i: number) {
	const c = center(g, i);
	const n = g.normales[i];
	const [a, b] = g.caras[i].map((k) => g.vertices[k]);
	const u = normalize(subtract(scale(sum(a, b), 0.5), c));
	// w = u × n: with u "up" and n towards the viewer, w ends up on the right.
	const w = cross(u, n);
	const points = g.caras[i].map((k) => {
		const p = subtract(g.vertices[k], c);
		return [dot(p, w), dot(p, u)] as [number, number];
	});
	const radius = Math.max(...points.map(([x, y]) => Math.hypot(x, y)));
	return { c, n, u, w, puntos: points, radio: radius };
}
