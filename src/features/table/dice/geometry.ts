/**
 * **La geometría de los dados**, pura (sin three ni el DOM): vértices,
 * caras, normales y el número de cada cara. La usan los tres niveles de
 * dados (three.js con física, CSS 3D y 2D) y la física.
 *
 * El resultado lo decide el motor (Rust) antes de lanzar. La física solo dice
 * qué cara quedó arriba; luego se **cambian los números** de las caras para
 * que esa lleve el del motor (`conResultado`). Así todas las pantallas
 * enseñan el mismo número aunque la física rebote algo distinto.
 *
 * Sin `Math.sin`/`Math.cos` en lo que decide la tirada (las semillas y los
 * empujes, en `azar.ts`): las geometrías sí los usan, pero dan lo mismo en
 * todas partes porque solo dependen de constantes.
 */

export type V3 = [number, number, number];

/** Los dados que se pintan (el d100 son dos d10: decenas y unidades). */
export type DieType = 4 | 6 | 8 | 10 | 12 | 20;

export type Geometry = {
	tipo: DieType;
	vertices: V3[];
	/** Índices de los vértices de cada cara, en sentido antihorario visto desde fuera. */
	caras: number[][];
	/** La normal de cada cara, hacia fuera y unitaria. */
	normales: V3[];
	/** El número de cada cara (en el d4, el de la cara que queda **abajo**). */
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

/** El centro de una cara. */
export function center(g: Geometry, face: number): V3 {
	const vs = g.caras[face].map((i) => g.vertices[i]);
	return scale(vs.reduce(sum, [0, 0, 0] as V3), 1 / vs.length);
}

/** Ordena los vértices de una cara en sentido antihorario alrededor de su normal. */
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

/** Un poliedro de un dado regular: cada cara, los vértices más lejanos en su dirección. */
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

/** Todos los dados del mismo tamaño: el vértice más lejano, a 0,62 del centro. */
function scaleVertices(vertices: V3[]): V3[] {
	const r = Math.max(...vertices.map(length));
	return vertices.map((v) => scale(v, 0.62 / r));
}

/**
 * Los números, como en los dados de verdad: caras opuestas suman `n + 1`.
 * Sin cara opuesta (el d4), en orden.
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
	// Cada cara mira al lado contrario de su vértice opuesto.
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
 * El d12 y el d20 son duales: las caras de uno miran a los vértices del
 * otro, con las coordenadas en el orden que toque (se prueban los seis).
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
 * El d10: trapezoedro pentagonal. Diez vértices en un anillo, alternando
 * arriba y abajo (`b`), y dos puntas a altura `h`. Para que cada cometa sea
 * plana, `h = b (1 + cos 36°) / (1 − cos 36°)`.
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
	// 0–9: caras opuestas suman 9 (como los de verdad).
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

/** La geometría de un dado (la misma cada vez: no se toca). */
export function geometry(kind: DieType): Geometry {
	let g = BUILT.get(kind);
	if (!g) {
		g = { 4: d4, 6: d6, 8: d8, 10: d10, 12: d12, 20: d20 }[kind]();
		BUILT.set(kind, g);
	}
	return g;
}

/** El d4 se lee por la cara de abajo; los demás, por la de arriba. */
export const isReadAtBottom = (kind: DieType) => kind === 4;

/**
 * La cara que se lee con el dado girado por `rotar` (de local a mundo):
 * la que más mira hacia arriba (+Y), o hacia abajo en el d4. Devuelve
 * también cuánto mira (1 = plana; menos de 0,9, el dado se quedó de canto).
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
 * Los números con los que hay que pintar el dado para que `cara` (la que
 * quedó arriba) muestre `valor`: se intercambia con la cara que lo tenía.
 */
export function withResult(g: Geometry, face: number, value: number): number[] {
	const values = [...g.valores];
	const holderIndex = values.indexOf(value);
	if (holderIndex < 0 || holderIndex === face) return values;
	[values[face], values[holderIndex]] = [values[holderIndex], values[face]];
	return values;
}

/**
 * En el d4, el número de cada esquina de una cara: el de la cara opuesta a
 * ese vértice (la que queda abajo cuando el vértice apunta arriba).
 */
export function d4Corners(g: Geometry, values: number[], face: number): number[] {
	return g.caras[face].map((v) => {
		const opposite = g.caras.findIndex((c) => !c.includes(v));
		return values[opposite] ?? 0;
	});
}

/**
 * El ángulo de cada esquina de una cara del d4, en radianes y en sentido
 * horario desde «arriba», contando desde la primera esquina (que queda en 0).
 * Se saca de los puntos de la cara: sus vértices van en sentido antihorario,
 * así que cada esquina está 120° **antes** que la anterior, no después.
 */
export function cornerAngles(points: [number, number][]): number[] {
	const [x0, y0] = points[0];
	const base = Math.atan2(x0, y0);
	return points.map(([x, y]) => Math.atan2(x, y) - base);
}

/** Una matriz 3×3 por filas. */
export type M3 = [number, number, number, number, number, number, number, number, number];

/**
 * El giro con el que la cara `cara` queda **de frente** a quien mira (+z) y su
 * «arriba» hacia arriba (+y), con `ladeo` radianes de giro sobre la vista.
 * Es la pose final de los dados en CSS 3D. El d4 se lee por la cara de abajo:
 * se le da la vuelta, para que quien mira vea la punta contraria a esa cara
 * (con su número repetido en las tres caras que la rodean).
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

/** Lo que se escribe en una cara (el d10 de decenas lleva «00», «10»…). */
export function faceText(kind: DieType, value: number, tens = false): string {
	// El 6 y el 9 llevan punto, como en los dados de verdad, para no confundirlos
	// (también el 60 y el 90 del d10 de decenas).
	const dot = (value === 6 || value === 9) && (tens || kind >= 8) ? "." : "";
	return tens ? `${value}0${dot}` : `${value}${dot}`;
}

/** Los dados que se pintan para una tirada de `caras` con `valor` (el d100, dos d10). */
export function diceForRoll(
	faces: number,
	value: number,
): { tipo: DieType; valor: number; decenas?: boolean }[] {
	if (faces === 100) {
		// 100 = «00» y «0»; si no, decenas y unidades.
		const v = value % 100;
		return [
			{ tipo: 10, valor: Math.floor(v / 10), decenas: true },
			{ tipo: 10, valor: v % 10 },
		];
	}
	if (faces === 10) return [{ tipo: 10, valor: value % 10 }];
	const kind = ([4, 6, 8, 12, 20] as const).find((t) => t === faces);
	// Un dado sin modelo (d3, d2…): se pinta un d6 con el número del motor.
	return [{ tipo: kind ?? 6, valor: kind ? value : Math.min(6, Math.max(1, value)) }];
}

/**
 * Una cara en su propio plano: el centro `c`, los ejes `u` (hacia el medio de
 * la primera arista: «arriba» del número) y `w` (`u × n`, «derecha») y sus
 * vértices en esas coordenadas, con `radio` el más lejano.
 */
export function facePlane(g: Geometry, i: number) {
	const c = center(g, i);
	const n = g.normales[i];
	const [a, b] = g.caras[i].map((k) => g.vertices[k]);
	const u = normalize(subtract(scale(sum(a, b), 0.5), c));
	// w = u × n: con u «arriba» y n hacia quien mira, w queda a la derecha.
	const w = cross(u, n);
	const points = g.caras[i].map((k) => {
		const p = subtract(g.vertices[k], c);
		return [dot(p, w), dot(p, u)] as [number, number];
	});
	const radius = Math.max(...points.map(([x, y]) => Math.hypot(x, y)));
	return { c, n, u, w, puntos: points, radio: radius };
}
