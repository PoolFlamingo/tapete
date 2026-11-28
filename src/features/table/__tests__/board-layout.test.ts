import { describe, expect, it } from "vitest";
import {
	type BoardLayoutConfig,
	boardLayoutFor,
	boardOrder,
	clampRatio,
	defaultBoardLayout,
	distribute,
	EMPTY,
	FACTORY_BOARD_LAYOUT,
	GAP,
	layoutBoard,
	MOBILE_BOARD_LAYOUT,
	modesFor,
	type Rect,
	ratioFromPointer,
} from "../board-layout";

const SCREEN: Rect = { x: 10, y: 20, w: 1280, h: 720 };

const config = (part: Partial<BoardLayoutConfig>): BoardLayoutConfig => ({
	...FACTORY_BOARD_LAYOUT,
	...part,
});

function overlap(a: Rect, b: Rect): boolean {
	return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

function isInside(a: Rect, r: Rect): boolean {
	return a.x >= r.x && a.y >= r.y && a.x + a.w <= r.x + r.w && a.y + a.h <= r.y + r.h;
}

/** Los rectángulos que se ven (los de «único» tienen los demás vacíos). */
const visibleItems = (rs: Rect[]) => rs.filter((r) => r.w > 0 && r.h > 0);

describe("repartir", () => {
	it("no devuelve nada sin tableros", () => {
		expect(distribute(0, SCREEN, config({ modo: "rejilla" }))).toEqual([]);
	});

	it("con un tablero ocupa todo", () => {
		expect(distribute(1, SCREEN, config({ modo: "rejilla" }))).toEqual([SCREEN]);
	});

	it("«único» deja el propio entero y los demás sin área", () => {
		const rs = distribute(4, SCREEN, config({ modo: "unico" }));
		expect(rs).toHaveLength(4);
		expect(rs[0]).toEqual(SCREEN);
		expect(rs.slice(1)).toEqual([EMPTY, EMPTY, EMPTY]);
	});

	for (const mode of ["dividido", "foco", "rejilla", "equipos"] as const) {
		for (let n = 2; n <= 10; n++) {
			it(`${mode} con ${n} tableros: dentro de la pantalla y sin solaparse`, () => {
				const teams = Array.from({ length: n }, (_, i) => (i % 3 === 0 ? null : i % 2));
				for (const strip of ["arriba", "derecha", "abajo"] as const) {
					for (const vertical of [true, false]) {
						const rs = distribute(
							n,
							SCREEN,
							config({ modo: mode, tira: strip, vertical }),
							n - 1,
							teams,
						);
						expect(rs).toHaveLength(n);
						const vis = visibleItems(rs);
						// «dividido» con más de dos cae a rejilla: todos se ven.
						expect(vis).toHaveLength(n);
						for (const r of vis) {
							expect(Number.isInteger(r.x) || Number.isFinite(r.x)).toBe(true);
							expect(isInside(r, SCREEN)).toBe(true);
						}
						for (let i = 0; i < vis.length; i++) {
							for (let j = i + 1; j < vis.length; j++) {
								expect(overlap(vis[i], vis[j])).toBe(false);
							}
						}
					}
				}
			});
		}
	}

	it("«dividido» reparte según la proporción, con el hueco entre los dos", () => {
		const [a, b] = distribute(
			2,
			SCREEN,
			config({ modo: "dividido", proporcion: 0.75, vertical: true }),
		);
		expect(a.h).toBe(SCREEN.h);
		expect(b.x).toBe(a.x + a.w + GAP);
		expect(a.w + GAP + b.w).toBe(SCREEN.w);
		expect(a.w).toBeGreaterThan(b.w);
	});

	it("«dividido» horizontal pone uno encima del otro", () => {
		const [a, b] = distribute(
			2,
			SCREEN,
			config({ modo: "dividido", proporcion: 0.5, vertical: false }),
		);
		expect(a.w).toBe(SCREEN.w);
		expect(b.y).toBe(a.y + a.h + GAP);
		expect(a.h + GAP + b.h).toBe(SCREEN.h);
	});

	it("«dividido» limita la proporción para que ninguno desaparezca", () => {
		expect(clampRatio(0)).toBe(0.2);
		expect(clampRatio(1)).toBe(0.8);
		const [a, b] = distribute(
			2,
			SCREEN,
			config({ modo: "dividido", proporcion: 0, vertical: true }),
		);
		expect(a.w).toBeGreaterThan(100);
		expect(b.w).toBeGreaterThan(a.w);
	});

	it("«foco» da el tablero grande al elegido y una tira al resto", () => {
		const rs = distribute(4, SCREEN, config({ modo: "foco", tira: "abajo" }), 2);
		const large = rs[2];
		for (const [i, r] of rs.entries()) {
			if (i === 2) continue;
			expect(large.w * large.h).toBeGreaterThan(r.w * r.h);
			expect(r.y).toBeGreaterThan(large.y + large.h - 1);
		}
	});

	it("«foco» con la tira a la derecha deja el grande a la izquierda", () => {
		const rs = distribute(3, SCREEN, config({ modo: "foco", tira: "derecha" }), 0);
		expect(rs[0].x).toBe(SCREEN.x);
		expect(rs[1].x).toBeGreaterThan(rs[0].x + rs[0].w - 1);
		expect(rs[1].x).toBe(rs[2].x);
	});

	it("«foco» con un grande fuera de rango usa el último", () => {
		const rs = distribute(3, SCREEN, config({ modo: "foco" }), 99);
		expect(rs[2].w).toBeGreaterThan(rs[0].w);
	});

	it("«rejilla» de 4 hace 2×2 en una pantalla apaisada", () => {
		const rs = distribute(4, SCREEN, config({ modo: "rejilla" }));
		expect(new Set(rs.map((r) => r.x)).size).toBe(2);
		expect(new Set(rs.map((r) => r.y)).size).toBe(2);
	});

	it("«rejilla» centra la última fila si no está llena", () => {
		const rs = distribute(3, SCREEN, config({ modo: "rejilla" }));
		// Con 3 hay una fila de 2 y otra de 1, o tres en fila: en cualquier caso, simétrico.
		const row = rs.filter((r) => r.y === rs[2].y);
		if (row.length === 1) {
			const left = rs[2].x - SCREEN.x;
			const right = SCREEN.x + SCREEN.w - (rs[2].x + rs[2].w);
			expect(Math.abs(left - right)).toBeLessThanOrEqual(1);
		}
	});

	it("«equipos» pone juntos a los compañeros del propio", () => {
		// Tableros 0 y 3 son del equipo 0; el 1 y el 2, del equipo 1.
		const rs = distribute(4, SCREEN, config({ modo: "equipos" }), 0, [0, 1, 1, 0]);
		const cell = (r: Rect) => `${r.x},${r.y}`;
		const order = [0, 3, 1, 2].map((i) => cell(rs[i]));
		// Las celdas siguen el orden de lectura de la rejilla.
		const readingOrder = [...rs].sort((a, b) => a.y - b.y || a.x - b.x).map(cell);
		expect(readingOrder).toEqual(order);
	});

	it("«equipos» deja a los que no tienen equipo al final", () => {
		const rs = distribute(3, SCREEN, config({ modo: "equipos" }), 0, [null, null, 0]);
		const readingOrder = [...rs.keys()].sort((a, b) => rs[a].y - rs[b].y || rs[a].x - rs[b].x);
		expect(readingOrder[0]).toBe(0);
	});

	it("aguanta una pantalla diminuta sin tamaños negativos", () => {
		for (const mode of ["dividido", "foco", "rejilla", "equipos"] as const) {
			const rs = distribute(10, { x: 0, y: 0, w: 30, h: 20 }, config({ modo: mode }));
			for (const r of rs) {
				expect(r.w).toBeGreaterThanOrEqual(0);
				expect(r.h).toBeGreaterThanOrEqual(0);
			}
		}
	});
});

describe("el modo del móvil", () => {
	// Un móvil en horizontal: 914 × 411 dp (menos la barra de arriba).
	const MOBILE: Rect = { x: 0, y: 52, w: 914, h: 359 };

	for (let n = 1; n <= 10; n++) {
		it(`con ${n} jugadores: siempre un tablero, el elegido, y nada se sale`, () => {
			for (let chosen = 0; chosen < n; chosen++) {
				const rs = distribute(n, MOBILE, MOBILE_BOARD_LAYOUT, chosen);
				expect(rs).toHaveLength(n);
				expect(visibleItems(rs)).toEqual([MOBILE]);
				expect(rs[chosen]).toEqual(MOBILE);
				for (const r of rs) expect(isInside(r, MOBILE) || r === EMPTY).toBe(true);
			}
		});
	}

	it("un elegido fuera de rango usa el último; sin nadie, nada", () => {
		expect(distribute(3, MOBILE, MOBILE_BOARD_LAYOUT, 9)[2]).toEqual(MOBILE);
		expect(distribute(3, MOBILE, MOBILE_BOARD_LAYOUT, -4)[0]).toEqual(MOBILE);
		expect(distribute(0, MOBILE, MOBILE_BOARD_LAYOUT)).toEqual([]);
	});

	it("no hay que elegirlo: no entra en los modos de ningún número de jugadores", () => {
		for (let n = 1; n <= 10; n++) expect(modesFor(n, true)).not.toContain("movil");
	});

	it("no cambia los modos de escritorio y tableta", () => {
		const rs = distribute(3, SCREEN, config({ modo: "rejilla" }));
		expect(visibleItems(rs)).toHaveLength(3);
	});
});

describe("modosPara", () => {
	it("con uno solo no hay nada que elegir", () => {
		expect(modesFor(1)).toEqual(["unico"]);
	});
	it("«dividido» solo con dos", () => {
		expect(modesFor(2)).toContain("dividido");
		expect(modesFor(3)).not.toContain("dividido");
	});
	it("«equipos» desde tres y solo si hay equipos", () => {
		expect(modesFor(2, true)).not.toContain("equipos");
		expect(modesFor(4)).not.toContain("equipos");
		expect(modesFor(4, true)).toContain("equipos");
	});
});

describe("requisitos de tamaño", () => {
	const hd: Rect = { x: 0, y: 0, w: 1280, h: 720 };
	for (const mode of ["foco", "rejilla", "equipos"] as const) {
		for (let n = 2; n <= 10; n++) {
			it(`${mode} con ${n}: todos miden al menos 40 × 28`, () => {
				for (const r of distribute(n, hd, config({ modo: mode }))) {
					expect(r.w).toBeGreaterThanOrEqual(40);
					expect(r.h).toBeGreaterThanOrEqual(28);
				}
			});
		}
	}
	for (let n = 2; n <= 10; n++) {
		it(`foco con ${n}: el grande es el mayor`, () => {
			const rs = distribute(n, hd, config({ modo: "foco" }), 0);
			for (const r of rs.slice(1)) expect(rs[0].w * rs[0].h).toBeGreaterThan(r.w * r.h);
		});
	}
});

describe("disposicionDe", () => {
	it("por defecto: dividido con 2 y foco con más", () => {
		expect(defaultBoardLayout(1).modo).toBe("unico");
		expect(defaultBoardLayout(2).modo).toBe("dividido");
		expect(defaultBoardLayout(6).modo).toBe("foco");
		// Quien solo mira ve todos los tableros iguales (y uno solo no cambia).
		expect(defaultBoardLayout(2, true).modo).toBe("rejilla");
		expect(defaultBoardLayout(4, true).modo).toBe("rejilla");
		expect(defaultBoardLayout(1, true).modo).toBe("unico");
	});
	it("la de quien mira se guarda aparte de la de quien juega", () => {
		const g = { 4: config({ modo: "equipos" }), [-4]: config({ modo: "foco" }) };
		expect(boardLayoutFor(g, 4, true, true).modo).toBe("foco");
		expect(boardLayoutFor(g, 4, true, false).modo).toBe("equipos");
		expect(boardLayoutFor({ 4: config({ modo: "foco" }) }, 4, false, true).modo).toBe("rejilla");
	});
	it("usa la guardada y recorta su proporción", () => {
		const g = { 2: config({ modo: "foco", proporcion: 5 }) };
		const d = boardLayoutFor(g, 2);
		expect(d.modo).toBe("foco");
		expect(d.proporcion).toBe(0.8);
	});
	it("descarta una guardada que no sirve para ese número", () => {
		expect(boardLayoutFor({ 3: config({ modo: "dividido" }) }, 3).modo).toBe("foco");
		expect(boardLayoutFor(undefined, 4).modo).toBe("foco");
	});
	it("«equipos» guardado sin equipos vuelve a la de fábrica", () => {
		const g = { 4: config({ modo: "equipos" }) };
		expect(boardLayoutFor(g, 4, false).modo).toBe("foco");
		expect(boardLayoutFor(g, 4, true).modo).toBe("equipos");
	});
});

describe("ordenTableros", () => {
	it("en local deja los asientos tal cual", () => {
		expect(boardOrder([0, 1, 2, 3], 2, true)).toEqual([0, 1, 2, 3]);
	});
	it("en red empieza por el propio y sigue por asiento", () => {
		expect(boardOrder([0, 1, 2, 3], 2, false)).toEqual([2, 3, 0, 1]);
	});
	it("quien mira (sin asiento) ve el orden de los asientos", () => {
		expect(boardOrder([0, 1, 2], null, false)).toEqual([0, 1, 2]);
		expect(boardOrder([0, 1, 2], 9, false)).toEqual([0, 1, 2]);
	});
});

describe("proporcionPorPuntero", () => {
	const r: Rect = { x: 100, y: 0, w: 1004, h: 600 };
	it("el puntero en la mitad da la mitad", () => {
		expect(ratioFromPointer(r, 100 + 502, 0, true)).toBeCloseTo(0.5, 2);
	});
	it("coincide con lo que reparte repartir()", () => {
		const c = config({ modo: "dividido", vertical: true, proporcion: 0.3 });
		const [a] = distribute(2, r, c);
		const p = ratioFromPointer(r, a.x + a.w + GAP / 2, 0, true);
		expect(p).toBeCloseTo(0.3, 2);
	});
	it("no pasa de los límites", () => {
		expect(ratioFromPointer(r, -500, 0, true)).toBe(0.2);
		expect(ratioFromPointer(r, 9999, 0, true)).toBe(0.8);
		expect(ratioFromPointer(r, 0, 9999, false)).toBe(0.8);
	});
});

describe("disponer en un móvil de pie", () => {
	it("las zonas dejan a la mano la mitad del ancho y la franja baja", () => {
		const d = layoutBoard(392, 800, 100, false, true);
		const left = Math.min(
			...Object.values(d.zonas)
				.filter((z) => z.w > 0)
				.map((z) => z.x),
		);
		expect(left).toBeGreaterThanOrEqual(392 * 0.5 - 1);
		expect(d.mano.w).toBeGreaterThan(150);
		expect(d.campo.h).toBeGreaterThan(800 - 120);
	});
	it("sin `movil` (o con sitio) no cambia nada", () => {
		expect(layoutBoard(392, 800, 100, false, false)).toEqual(layoutBoard(392, 800));
		expect(layoutBoard(1400, 900, 100, true, true)).toEqual(layoutBoard(1400, 900, 100, true));
		expect(layoutBoard(873, 392, 100, false, true)).toEqual(layoutBoard(873, 392));
	});
});
