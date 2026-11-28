import { type PointerEvent, useEffect, useMemo } from "react";
import type { CardId } from "@/bindings/CardId";
import { useTable } from "@/stores/table-store";

/**
 * **Leer una carta en grande** (la vista grande, `vista-grande.tsx`). Con el
 * ratón o el lápiz es entrar y salir de la carta; con el dedo no hay «encima»,
 * así que es un toque: la carta tocada se queda en grande hasta que se toca
 * otra, se toca fuera o se pulsa su botón de cerrar. Los 11 sitios de la
 * mesa que la enseñan pasan por aquí, así que tocar y señalar se comportan
 * igual en todos.
 */

export type EnlargeEvent = "entra" | "sale" | "toque";

/** Los punteros con los que se puede estar «encima» de una carta. */
export function hasHover(pointerKind: string): boolean {
	return pointerKind === "mouse" || pointerKind === "pen";
}

/**
 * La carta en grande tras un evento sobre `id`: `undefined` si no cambia nada.
 * Salir solo la quita si es ella la que está (si ya se pasó a otra, no).
 */
export function hoverAfter<T extends number | string>(
	current: T | null,
	id: T,
	enlargeEvent: EnlargeEvent,
	pointerKind: string,
): T | null | undefined {
	if (hasHover(pointerKind)) {
		if (enlargeEvent === "entra") return id;
		if (enlargeEvent === "sale") return current === id ? null : undefined;
		return undefined;
	}
	// Con el dedo, entrar y salir son bajar y subir el dedo: solo vale el toque.
	return enlargeEvent === "toque" ? id : undefined;
}

function apply(id: CardId, enlargeEvent: EnlargeEvent, kind: string) {
	const m = useTable.getState();
	const next = hoverAfter(m.sobre, id, enlargeEvent, kind);
	if (next !== undefined && next !== m.sobre) m.setSobre(next);
}

export type EnlargeHandlers = {
	// táctil: un toque (`onPointerUp`); entrar y salir son del ratón.
	onPointerEnter: (e: PointerEvent) => void;
	onPointerLeave: (e: PointerEvent) => void;
	onPointerUp: (e: PointerEvent) => void;
	/** Marca para que tocar fuera de lo que se lee no la cierre al tocarlo a ella. */
	"data-lee": "";
};

const IGNORE_TOUCH = (): void => {};

/**
 * Los manejadores para leer `id` en grande. `conToque: false` para lo que ya
 * tiene su propio gesto de toque (las cartas del tablero: tocar, mantener o
 * arrastrar son tres cosas distintas, `tablero.tsx`).
 */
export function enlargeHandlers(id: CardId, withTouch = true): EnlargeHandlers {
	return {
		// táctil: un toque (`onPointerUp` con el dedo); entrar y salir son del ratón.
		onPointerEnter: (e) => apply(id, "entra", e.pointerType),
		onPointerLeave: (e) => apply(id, "sale", e.pointerType),
		onPointerUp: withTouch ? (e) => apply(id, "toque", e.pointerType) : IGNORE_TOUCH,
		"data-lee": "",
	};
}

/** `manejadoresLeer` para un componente con una carta fija (o ninguna: `null`). */
export function useEnlarge(id: CardId | null, withTouch = true): EnlargeHandlers | undefined {
	return useMemo(() => (id === null ? undefined : enlargeHandlers(id, withTouch)), [id, withTouch]);
}

/** Quita la carta que se lee en grande (el botón de cerrar y el toque fuera). */
export function closeEnlarged() {
	useTable.getState().setSobre(null);
}

/** ¿Es lo tocado algo que ya sabe leerse en grande (y no debe cerrarse)? */
export const ENLARGEABLE_SELECTOR = "[data-lee],[data-carta],[data-lee-cierra]";

/**
 * El clic que llega tras el toque que cerró la lectura no hace nada: la carta
 * grande tapaba lo de debajo («Pasar turno», la vida, robar) y la persona solo
 * quería cerrarla. Un solo clic, y solo si llega pronto.
 */
function swallowClick() {
	const swallow = (e: MouseEvent) => {
		e.stopPropagation();
		e.preventDefault();
		remove();
	};
	const remove = () => {
		window.removeEventListener("click", swallow, true);
		window.clearTimeout(timeout);
	};
	const timeout = window.setTimeout(remove, 700);
	window.addEventListener("click", swallow, true);
}

/**
 * Con el dedo, tocar fuera de lo que se lee cierra la lectura, y ese toque no
 * hace nada más (`tragarElClic`). Los toques sobre algo que se lee
 * (`SELECTOR_LEIBLE`) no la cierran: la cambian ellos.
 */
export function useCloseOnOutsideTap(isOpen: boolean, close: () => void) {
	useEffect(() => {
		if (!isOpen) return;
		const onDown = (e: globalThis.PointerEvent) => {
			if (hasHover(e.pointerType)) return;
			if (e.target instanceof Element && e.target.closest(ENLARGEABLE_SELECTOR)) return;
			swallowClick();
			close();
		};
		window.addEventListener("pointerdown", onDown, true);
		return () => window.removeEventListener("pointerdown", onDown, true);
	}, [isOpen, close]);
}

/** Lo que se deja libre arriba (la barra de la mesa) y abajo en la pantalla, en px. */
const VERTICAL_MARGIN = 64;

/**
 * El ancho de la vista grande que cabe en una ventana de `altoVentana` px de
 * alto: el de Ajustes, salvo que la carta (63 × 88) no quepa de arriba abajo
 * (un móvil en horizontal mide ~411). `reserva`: lo que se necesita debajo
 * para el panel de estado. Nunca baja de 120 px.
 */
export function enlargedWidth(width: number, windowHeight: number, reserved = 0): number {
	const fits = ((windowHeight - VERTICAL_MARGIN - reserved) * 63) / 88;
	return Math.max(120, Math.min(width, Math.floor(fits)));
}

/** El margen de la carta en grande con los bordes de un móvil, en px. */
export const MOBILE_ENLARGE_MARGIN = 8;
/** El hueco que se deja para la X de cerrar (fuera de la carta) en un móvil, en px. */
export const MOBILE_CLOSE_GAP = 48;
/** El ancho del panel de estado al lado de la carta, con el móvil de lado, en px. */
export const ENLARGE_PANEL_WIDTH = 176;
/** Lo que se reserva para el panel de estado bajo la carta, con el móvil de pie, en px. */
const ENLARGE_PANEL_HEIGHT = 120;

/**
 * **El tamaño de la carta en grande en un móvil**: la carta entera dentro de la
 * pantalla, a su proporción (63 × 88), lo más grande que quepa. De lado, la carta
 * ocupa el alto y la X (y el panel de estado, si lo hay) van a su lado; de pie,
 * ocupa el ancho y la X y el panel van debajo. Así la X nunca tapa el título.
 * `caras`: 1, o 2 para una de dos caras (una junto a otra).
 */
export function mobileEnlargedSize(
	windowWidth: number,
	windowHeight: number,
	horizontal: boolean,
	faces: number,
	withPanel: boolean,
): { ancho: number; alto: number } {
	const m = MOBILE_ENLARGE_MARGIN;
	const gap = 8;
	const n = Math.max(1, faces);
	let width: number;
	let height: number;
	if (horizontal) {
		height = windowHeight - 2 * m;
		width = (height * 63) / 88;
		const free =
			windowWidth - 2 * m - MOBILE_CLOSE_GAP - (withPanel ? ENLARGE_PANEL_WIDTH + gap : 0);
		if (n * width + (n - 1) * gap > free) {
			width = (free - (n - 1) * gap) / n;
			height = (width * 88) / 63;
		}
	} else {
		width = (windowWidth - 2 * m - (n - 1) * gap) / n;
		height = (width * 88) / 63;
		const free = windowHeight - 2 * m - MOBILE_CLOSE_GAP - (withPanel ? ENLARGE_PANEL_HEIGHT : 0);
		if (height > free) {
			height = free;
			width = (height * 63) / 88;
		}
	}
	const a = Math.max(60, Math.floor(width));
	return { ancho: a, alto: Math.floor((a * 88) / 63) };
}
