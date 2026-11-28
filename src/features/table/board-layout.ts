/**
 * **Geometría de la mesa en pantalla.** Dado el tamaño del tablero, dónde
 * va cada zona (campo, mano, biblioteca, cementerio…). Es solo de pantalla:
 * dónde está cada carta en el campo lo guarda el motor (`Pos`, 0–10.000) y
 * aquí solo se convierte a píxeles.
 *
 * `repartir` (Fase G) reparte varios tableros en la pantalla; `disponer`
 * reparte las zonas dentro de uno.
 */

export type Rect = { x: number; y: number; w: number; h: number };

/** Proporción de una carta (63 × 88 mm). */
export const ASPECT_RATIO = 63 / 88;
/** Lo más lejos que llega una posición del motor en cada eje. */
export const MAX_POS = 10_000;

export type ScreenZone = "biblioteca" | "cementerio" | "exilio" | "mando" | "banquillo";

export type BoardLayout = {
	tablero: Rect;
	/**
	 * Donde se convierten las posiciones del motor en píxeles. Sin zoom es el
	 * hueco del campo; con él (`gestos.ts::conVista`) es el campo ampliado.
	 */
	campo: Rect;
	/** Con zoom, el hueco del campo que se ve de verdad. */
	visible?: Rect;
	mano: Rect;
	zonas: Record<ScreenZone, Rect>;
	/** Medida de una carta del campo (sin girar). */
	carta: { w: number; h: number };
	/** Medida de una carta de la mano y de las zonas. */
	cartaPequena: { w: number; h: number };
};

/**
 * Reparte el tablero: el campo arriba; abajo, la mano a la izquierda y las
 * zonas a la derecha. `tamano` es el de Ajustes > Mesa (25–200 %).
 */
export function layoutBoard(
	w: number,
	h: number,
	sizePercent = 100,
	withSideboard = false,
	mobile = false,
): BoardLayout {
	const scale = Math.max(0.25, Math.min(2, sizePercent / 100));
	// La franja de abajo: un 22 % del alto, entre 90 y 220 px.
	let band = Math.round(Math.max(90, Math.min(220, h * 0.22)));
	const zoneCount = withSideboard ? 5 : 4;
	const gap = 8;
	let ch = band - 26;
	let cw = Math.round(ch * ASPECT_RATIO);
	// En un móvil de pie (~390 de ancho) las zonas a la altura de la franja ocupaban más
	// que la pantalla y la mano se quedaba sin sitio: ahí las zonas (y las cartas
	// pequeñas) se encogen hasta dejar a la mano la mitad del ancho.
	if (mobile && zoneCount * (cw + gap) + gap > w * 0.5) {
		cw = Math.max(20, Math.floor((w * 0.5 - gap) / zoneCount - gap));
		ch = Math.round(cw / ASPECT_RATIO);
		// Y la franja baja con ellas: lo que sobra es para el campo.
		band = Math.max(90, ch + 26);
	}
	const battlefield: Rect = { x: 0, y: 0, w, h: Math.max(0, h - band) };
	const zonesWidth = zoneCount * (cw + gap) + gap;
	const zonesY = h - band + 8;
	const names: ScreenZone[] = withSideboard
		? ["mando", "banquillo", "biblioteca", "cementerio", "exilio"]
		: ["mando", "biblioteca", "cementerio", "exilio"];
	const zones = {} as Record<ScreenZone, Rect>;
	names.forEach((n, i) => {
		zones[n] = { x: w - zonesWidth + gap + i * (cw + gap), y: zonesY, w: cw, h: ch };
	});
	if (!withSideboard) zones.banquillo = { x: -1000, y: -1000, w: 0, h: 0 };
	const hand: Rect = { x: 8, y: h - band, w: Math.max(0, w - zonesWidth - 16), h: band };
	// En el campo, la carta se ve algo más grande que en la franja.
	const fh = Math.round(Math.min(battlefield.h * 0.24, 240) * scale);
	return {
		tablero: { x: 0, y: 0, w, h },
		campo: battlefield,
		mano: hand,
		zonas: zones,
		carta: { w: Math.round(fh * ASPECT_RATIO), h: fh },
		cartaPequena: { w: cw, h: ch },
	};
}

/** El centro en píxeles de una posición del motor dentro del campo. */
export function posToPx(battlefield: Rect, p: { x: number; y: number }): { x: number; y: number } {
	return {
		x: battlefield.x + (p.x / MAX_POS) * battlefield.w,
		y: battlefield.y + (p.y / MAX_POS) * battlefield.h,
	};
}

/** La posición del motor de un punto del campo (recortada al campo). */
export function pxToPos(battlefield: Rect, x: number, y: number): { x: number; y: number } {
	const rx = battlefield.w > 0 ? (x - battlefield.x) / battlefield.w : 0;
	const ry = battlefield.h > 0 ? (y - battlefield.y) / battlefield.h : 0;
	const clamp = (v: number) => Math.round(Math.max(0, Math.min(1, v)) * MAX_POS);
	return { x: clamp(rx), y: clamp(ry) };
}

/** ¿Está el punto dentro del rectángulo? */
export function isInside(r: Rect, x: number, y: number): boolean {
	return x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;
}

/**
 * Las posiciones de las cartas de la mano en abanico: el centro de cada una
 * y su giro. Si no caben, se solapan.
 */
export function fan(
	hand: Rect,
	n: number,
	card: { w: number; h: number },
): { x: number; y: number; giro: number }[] {
	if (n === 0) return [];
	const step = n > 1 ? Math.min(card.w * 0.92, (hand.w - card.w) / (n - 1)) : 0;
	const total = step * (n - 1) + card.w;
	const x0 = hand.x + (hand.w - total) / 2 + card.w / 2;
	const middle = (n - 1) / 2;
	return Array.from({ length: n }, (_, i) => {
		const d = n > 1 ? (i - middle) / Math.max(middle, 1) : 0;
		return {
			x: x0 + i * step,
			y: hand.y + hand.h / 2 + Math.abs(d) * 6,
			giro: d * Math.min(8, n),
		};
	});
}

// ── Varios tableros (Fase G) ──────────────────────────────────────────────

/**
 * Cómo se reparten los tableros:
 * - `unico`: se ve uno y los chips de jugador cambian de tablero.
 * - `dividido`: dos tableros, uno al lado del otro o uno encima del otro.
 * - `foco`: uno grande y los demás en miniatura en una tira.
 * - `rejilla`: todos iguales.
 * - `equipos`: rejilla con los compañeros juntos.
 * - `movil`: un tablero a la vez, el del asiento que se mira, y los demás no
 *   se pintan (ni miniaturas); se cambia desde la barra de asientos. No se
 *   elige ni se recuerda: en un móvil se fuerza (`useDisposicion`).
 */
export type BoardLayoutMode = "unico" | "dividido" | "foco" | "rejilla" | "equipos" | "movil";

export type StripSide = "arriba" | "derecha" | "abajo";

export type BoardLayoutConfig = {
	modo: BoardLayoutMode;
	/** Dónde va la tira de miniaturas en «foco». */
	tira: StripSide;
	/** En «dividido», la parte que se lleva el primero (0,2–0,8). */
	proporcion: number;
	/** En «dividido», uno al lado del otro (vertical) o uno encima del otro. */
	vertical: boolean;
};

/** La disposición que se fuerza en el móvil: no depende de los ajustes ni de cuántos juegan. */
export const MOBILE_BOARD_LAYOUT: BoardLayoutConfig = {
	modo: "movil",
	tira: "abajo",
	proporcion: 0.7,
	vertical: true,
};

export const FACTORY_BOARD_LAYOUT: BoardLayoutConfig = {
	modo: "unico",
	tira: "abajo",
	proporcion: 0.7,
	vertical: true,
};

/** Los modos que tienen sentido con `n` tableros (y, el de equipos, solo si los hay). */
export function modesFor(n: number, withTeams = false): BoardLayoutMode[] {
	if (n <= 1) return ["unico"];
	if (n === 2) return ["unico", "dividido", "foco", "rejilla"];
	return withTeams ? ["unico", "foco", "rejilla", "equipos"] : ["unico", "foco", "rejilla"];
}

/** Hueco entre tableros, en píxeles. */
export const GAP = 4;
/** La parte más pequeña que se le deja a un lado del «dividido». */
export const MIN_RATIO = 0.2;
export const MAX_RATIO = 0.8;

export function clampRatio(p: number): number {
	return Math.max(MIN_RATIO, Math.min(MAX_RATIO, p));
}

/** Parte `total` píxeles en `n` trozos separados por `HUECO`, sin pasarse ni solapar. */
function slices(total: number, n: number): { inicio: number; largo: number }[] {
	const free = Math.max(0, total - GAP * (n - 1));
	const base = Math.floor(free / n);
	return Array.from({ length: n }, (_, i) => ({ inicio: i * (base + GAP), largo: base }));
}

/** La rejilla de `n` celdas dentro de `r`: la que deja las celdas más grandes. */
function gridRects(n: number, r: Rect): Rect[] {
	let best = { cols: 1, area: -1 };
	for (let cols = 1; cols <= n; cols++) {
		const rows = Math.ceil(n / cols);
		const w = (r.w - GAP * (cols - 1)) / cols;
		const h = (r.h - GAP * (rows - 1)) / rows;
		const area = Math.max(0, w) * Math.max(0, h);
		if (area > best.area) best = { cols, area };
	}
	const cols = best.cols;
	const rows = Math.ceil(n / cols);
	const xs = slices(r.w, cols);
	const ys = slices(r.h, rows);
	const cells: Rect[] = [];
	for (let i = 0; i < n; i++) {
		const row = Math.floor(i / cols);
		const inRow = row === rows - 1 ? n - row * cols : cols;
		// La última fila, si no está llena, se centra.
		const shift = Math.floor(((cols - inRow) * (xs[0].largo + GAP)) / 2);
		const x = xs[i % cols];
		const y = ys[row];
		cells.push({
			x: r.x + x.inicio + (row === rows - 1 ? shift : 0),
			y: r.y + y.inicio,
			w: x.largo,
			h: y.largo,
		});
	}
	return cells;
}

/**
 * Reparte `n` tableros en `r`. El resultado tiene un rectángulo por tablero,
 * en el mismo orden (el 0 es el propio). `grande` es el tablero que se ve
 * grande en «foco» (por defecto, el propio); `equipos`, el equipo de cada
 * tablero (`null`: sin equipo) para el modo «equipos».
 *
 * Es solo geometría de pantalla: nunca se solapan ni se salen de `r`.
 */
export function distribute(
	n: number,
	r: Rect,
	c: BoardLayoutConfig,
	large = 0,
	teams: (number | null)[] = [],
): Rect[] {
	if (n <= 0) return [];
	if (c.modo === "movil") return distributeMobile(n, r, large);
	if (n === 1 || c.modo === "unico") return [r, ...Array.from({ length: n - 1 }, () => EMPTY)];
	const mode = c.modo === "dividido" && n !== 2 ? "rejilla" : c.modo;
	switch (mode) {
		case "dividido": {
			const p = clampRatio(c.proporcion);
			if (c.vertical) {
				const free = r.w - GAP;
				const a = Math.floor(free * p);
				return [
					{ x: r.x, y: r.y, w: a, h: r.h },
					{ x: r.x + a + GAP, y: r.y, w: free - a, h: r.h },
				];
			}
			const free = r.h - GAP;
			const a = Math.floor(free * p);
			return [
				{ x: r.x, y: r.y, w: r.w, h: a },
				{ x: r.x, y: r.y + a + GAP, w: r.w, h: free - a },
			];
		}
		case "foco": {
			const g = Math.max(0, Math.min(n - 1, large));
			const others = Array.from({ length: n }, (_, i) => i).filter((i) => i !== g);
			const output: Rect[] = new Array(n);
			const horizontal = c.tira === "arriba" || c.tira === "abajo";
			const side = horizontal ? r.h : r.w;
			// La tira nunca se come más del 40 % de la pantalla.
			const thickness = Math.floor(
				Math.min(
					side * 0.4,
					horizontal
						? Math.max(60, Math.min(160, r.h * 0.22))
						: Math.max(100, Math.min(280, r.w * 0.22)),
				),
			);
			let body: Rect;
			let strip: Rect;
			if (c.tira === "arriba") {
				strip = { x: r.x, y: r.y, w: r.w, h: thickness };
				body = { x: r.x, y: r.y + thickness + GAP, w: r.w, h: r.h - thickness - GAP };
			} else if (c.tira === "abajo") {
				body = { x: r.x, y: r.y, w: r.w, h: r.h - thickness - GAP };
				strip = { x: r.x, y: r.y + body.h + GAP, w: r.w, h: thickness };
			} else {
				body = { x: r.x, y: r.y, w: r.w - thickness - GAP, h: r.h };
				strip = { x: r.x + body.w + GAP, y: r.y, w: thickness, h: r.h };
			}
			output[g] = body;
			const parts = slices(horizontal ? strip.w : strip.h, others.length);
			others.forEach((i, k) => {
				output[i] = horizontal
					? { x: strip.x + parts[k].inicio, y: strip.y, w: parts[k].largo, h: strip.h }
					: { x: strip.x, y: strip.y + parts[k].inicio, w: strip.w, h: parts[k].largo };
			});
			return output;
		}
		case "equipos": {
			// Los compañeros juntos: primero el equipo del propio y luego los demás
			// por equipo; los que no tienen equipo, al final, cada uno por su orden.
			const mine = teams[0] ?? null;
			// El propio primero; luego sus compañeros; luego los demás equipos por
			// número; al final, los que no tienen equipo, cada uno por su orden.
			const key = (i: number): number => {
				if (i === 0) return -1e9;
				const e = teams[i] ?? null;
				if (e === null) return 1e6 + i;
				return e === mine ? -1e6 + i : e * 100 + i;
			};
			const order = Array.from({ length: n }, (_, i) => i).sort((a, b) => key(a) - key(b) || a - b);
			const cells = gridRects(n, r);
			const output: Rect[] = new Array(n);
			order.forEach((board, k) => {
				output[board] = cells[k];
			});
			return output;
		}
		default:
			return gridRects(n, r);
	}
}

/**
 * El modo del móvil: el tablero `grande` (el que se mira) ocupa toda la
 * pantalla y los demás no tienen área, así que no se pintan. Nunca se sale de `r`.
 */
export function distributeMobile(n: number, r: Rect, large: number): Rect[] {
	const g = Math.max(0, Math.min(n - 1, large));
	return Array.from({ length: n }, (_, i) => (i === g ? r : EMPTY));
}

/** Un rectángulo sin área, para los tableros que no se ven. */
export const EMPTY: Rect = { x: 0, y: 0, w: 0, h: 0 };

/** La disposición con que empieza una partida de `n` jugadores. */
export function defaultBoardLayout(n: number, spectator = false): BoardLayoutConfig {
	// Quien solo mira no tiene tablero propio: de entrada, todos iguales.
	if (spectator && n >= 2) return { ...FACTORY_BOARD_LAYOUT, modo: "rejilla" };
	return { ...FACTORY_BOARD_LAYOUT, modo: n <= 1 ? "unico" : n === 2 ? "dividido" : "foco" };
}

/**
 * Dónde se recuerda la disposición de `n` jugadores: la de quien mira va
 * aparte (negativa) de la de quien juega.
 */
export const boardLayoutKey = (n: number, spectator: boolean) => (spectator ? -n : n);

/** La que vale para `n` jugadores: la guardada si sirve, y si no, la de fábrica. */
export function boardLayoutFor(
	saved: Record<number, BoardLayoutConfig> | undefined,
	n: number,
	withTeams = false,
	spectator = false,
): BoardLayoutConfig {
	const g = saved?.[boardLayoutKey(n, spectator)];
	if (!g || !modesFor(n, withTeams).includes(g.modo)) return defaultBoardLayout(n, spectator);
	return { ...FACTORY_BOARD_LAYOUT, ...g, proporcion: clampRatio(g.proporcion) };
}

/**
 * El orden en que se reparten los tableros. En red, el propio primero y los
 * demás por asiento a partir de él; en una partida local de varios, el de los
 * asientos tal cual, para que al cambiar de jugador los tableros no salten.
 */
export function boardOrder(seats: number[], me: number | null, local: boolean): number[] {
	const i = me === null ? -1 : seats.indexOf(me);
	if (local || i <= 0) return [...seats];
	return [...seats.slice(i), ...seats.slice(0, i)];
}

/** La proporción que corresponde a un puntero en `(x, y)` al arrastrar el separador de «dividido». */
export function ratioFromPointer(r: Rect, x: number, y: number, vertical: boolean): number {
	const length = (vertical ? r.w : r.h) - GAP;
	if (length <= 0) return FACTORY_BOARD_LAYOUT.proporcion;
	return clampRatio(((vertical ? x - r.x : y - r.y) - GAP / 2) / length);
}
