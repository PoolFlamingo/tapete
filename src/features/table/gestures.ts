import type { BoardLayout, Rect } from "./board-layout";

/**
 * **Los gestos de la mesa con el dedo**, sin React (el hook y los componentes
 * son finos y viven en `tablero.tsx`). Lo que se mide aquí es lo mismo con el
 * ratón y con el dedo, por los `pointer events`; solo cambian los umbrales.
 */

/** Cuánto se mueve el dedo antes de que sea un arrastre, en px (plan del móvil, B6.0). */
export const TOUCH_DRAG_THRESHOLD = 8;
/** Lo mismo con el ratón o el lápiz de una tableta con puntero fino. */
export const MOUSE_DRAG_THRESHOLD = 5;

/** El umbral de arrastre según con qué se toca (`PointerEvent.pointerType`). */
export function thresholdFor(kind: string): number {
	return kind === "touch" ? TOUCH_DRAG_THRESHOLD : MOUSE_DRAG_THRESHOLD;
}

/** ¿Se ha movido lo bastante para que sea un arrastre y no un toque? */
export function isDrag(kind: string, dx: number, dy: number): boolean {
	return Math.hypot(dx, dy) >= thresholdFor(kind);
}

// ── Doble toque ──────────────────────────────────────────────────────────

/** Lo que pueden separarse dos toques en el tiempo para ser un doble toque, en ms. */
export const DOUBLE_TAP_MS = 300;
/** Y en el espacio, en px. */
export const DOUBLE_TAP_PX = 30;

export interface DoubleTapDetector {
	/**
	 * Apunta un toque sobre `id` y dice si es el segundo de un doble toque.
	 * Tras un doble toque, el siguiente empieza de cero (tres no son dos dobles).
	 */
	toque(id: number, tMs: number, x: number, y: number): boolean;
	olvidar(): void;
}

export function createDoubleTap(ms = DOUBLE_TAP_MS, px = DOUBLE_TAP_PX): DoubleTapDetector {
	let last: { id: number; t: number; x: number; y: number } | null = null;
	return {
		toque(id, t, x, y) {
			const u = last;
			if (u && u.id === id && t - u.t <= ms && Math.hypot(x - u.x, y - u.y) <= px) {
				last = null;
				return true;
			}
			last = { id, t, x, y };
			return false;
		},
		olvidar() {
			last = null;
		},
	};
}

// ── Mover y acercar el tablero con dos dedos ─────────────────────────────

export type ScreenPoint = { x: number; y: number };

/**
 * Cómo se ve el campo: el zoom `s` (1 = entero) y cuánto se ha corrido
 * (`tx`, `ty`, en px de pantalla, siempre ≤ 0: el campo ampliado nunca deja
 * un hueco al borde).
 */
export type BattlefieldView = { s: number; tx: number; ty: number };

export const FULL_VIEW: BattlefieldView = { s: 1, tx: 0, ty: 0 };
export const MIN_ZOOM = 1;
export const MAX_ZOOM = 3;

export function isFullView(v: BattlefieldView): boolean {
	return v.s === 1 && v.tx === 0 && v.ty === 0;
}

/** Recorta la vista: zoom entre `ZOOM_MIN` y `ZOOM_MAX` y el campo siempre cubriendo `w × h`. */
export function clampView(v: BattlefieldView, w: number, h: number): BattlefieldView {
	const s = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, v.s));
	const tx = Math.max(w - w * s, Math.min(0, v.tx));
	const ty = Math.max(h - h * s, Math.min(0, v.ty));
	return { s, tx, ty };
}

const midpoint = (a: ScreenPoint, b: ScreenPoint): ScreenPoint => ({
	x: (a.x + b.x) / 2,
	y: (a.y + b.y) / 2,
});
const distance = (a: ScreenPoint, b: ScreenPoint): number => Math.hypot(b.x - a.x, b.y - a.y);

/**
 * La vista tras mover dos dedos: el punto del campo que estaba bajo el medio
 * de los dedos al empezar sigue bajo el medio de los dedos ahora (se acerca o
 * aleja con lo que se separan y se corre con lo que se mueven). Los puntos
 * van relativos a la esquina del campo.
 */
export function twoFingerView(
	initial: { vista: BattlefieldView; a: ScreenPoint; b: ScreenPoint },
	now: { a: ScreenPoint; b: ScreenPoint },
	w: number,
	h: number,
): BattlefieldView {
	const d0 = distance(initial.a, initial.b);
	const k = d0 < 1 ? 1 : distance(now.a, now.b) / d0;
	const s = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, initial.vista.s * k));
	const actualScale = s / initial.vista.s;
	const m0 = midpoint(initial.a, initial.b);
	const m1 = midpoint(now.a, now.b);
	return clampView(
		{
			s,
			tx: m1.x - actualScale * (m0.x - initial.vista.tx),
			ty: m1.y - actualScale * (m0.y - initial.vista.ty),
		},
		w,
		h,
	);
}

/**
 * El `transform` de CSS (origen arriba a la izquierda) que lleva lo pintado
 * con la vista `de` a como se vería con la vista `a`: se usa mientras los
 * dedos se mueven, para no repintar todas las cartas en cada fotograma.
 */
export function transformBetween(from: BattlefieldView, a: BattlefieldView): string {
	const k = a.s / from.s;
	return `translate(${a.tx - k * from.tx}px, ${a.ty - k * from.ty}px) scale(${k})`;
}

/**
 * La disposición del tablero vista con `v`: `campo` pasa a ser el campo
 * ampliado y corrido (todo lo que convierte posiciones del motor a píxeles
 * y al revés sigue valiendo sin saber del zoom), `carta` crece con él y
 * `visible` guarda el hueco que se ve de verdad (donde se suelta algo en el
 * campo y lo que se recorta).
 */
export function withView(d: BoardLayout, v: BattlefieldView): BoardLayout {
	if (isFullView(v)) return d;
	const battlefield: Rect = {
		x: d.campo.x + v.tx,
		y: d.campo.y + v.ty,
		w: d.campo.w * v.s,
		h: d.campo.h * v.s,
	};
	return {
		...d,
		visible: d.campo,
		campo: battlefield,
		carta: { w: d.carta.w * v.s, h: d.carta.h * v.s },
	};
}

// ── El clic que llega al soltar tras abrir un menú ───────────────────────

export interface ClickAfterMenuFilter {
	/** Se abrió un menú contextual (clic derecho o pulsación larga). */
	menu(): void;
	/** Empieza otro toque o pulsación: el siguiente clic ya es suyo. */
	bajar(): void;
	/** Llega un clic: `true` si hay que descartarlo (es el que cierra la pulsación larga). */
	clic(): boolean;
}

/**
 * Mantener el dedo sobre algo que también hace algo al tocarlo (la biblioteca
 * roba, una miniatura cambia de tablero, un `−` resta) abre el menú pero, al
 * soltar, llega además el clic. Ese clic no se quiere: se descarta el primero
 * que llega tras abrir un menú sin otro toque de por medio.
 */
export function createClickAfterMenuFilter(): ClickAfterMenuFilter {
	let pending = false;
	return {
		menu() {
			pending = true;
		},
		bajar() {
			pending = false;
		},
		clic() {
			const was = pending;
			pending = false;
			return was;
		},
	};
}
