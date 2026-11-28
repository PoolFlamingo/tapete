import { type RefObject, useLayoutEffect } from "react";
import type { CardId } from "@/bindings/CardId";
import { useReplay } from "@/stores/replay-store";
import { useNoAnimations } from "./fps";

/**
 * **Animar el cambio de sitio de una carta** (FLIP): se apunta dónde estaba
 * cada carta en pantalla la última vez que se pintó y, si aparece en otro
 * sitio (otra zona, otra posición), se anima desde allí. Vale también para
 * lo que mueve el motor (robar, moler, organizar). Con «Reducir
 * animaciones», nada.
 *
 * Los sitios se apuntan por **ámbito**: el tablero grande y cada tipo de
 * miniatura tienen su escala, y un sitio de uno no sirve en el otro.
 */
const lastPositions = new Map<string, { x: number; y: number; t: number }>();
const DURATION = 180;
/**
 * Las cartas que se acaban de arrastrar (aquí o por otro): ya se vieron ir
 * a su sitio, así que al llegar el movimiento no se animan otra vez desde
 * donde estaban.
 */
const dragTimes = new Map<CardId, number>();
const DRAG_GRACE_MS = 1500;

/** Apunta que estas cartas se están arrastrando (o se acaban de soltar). */
export function markDragged(ids: CardId[]) {
	const t = performance.now();
	for (const id of ids) dragTimes.set(id, t);
}
/** Un sitio apuntado hace más de esto ya no cuenta (la carta se fue a una zona oculta). */
const EXPIRES_MS = 5000;

const key = (scope: string, id: CardId) => `${scope}:${id}`;

/**
 * Olvida dónde estaba cada carta: tras cambiar de tablero o saltar en una
 * repetición, lo de antes no es de donde vienen las cartas de ahora.
 */
export function forgetPositions() {
	lastPositions.clear();
}

/**
 * Cuánto dura (ms) deslizar una carta en una repetición: 0 si no hay
 * repetición, si el paso es un salto grande o si el sistema pide no animar.
 * Rust manda la partida de cada punto sin el movimiento de por medio; lo suave
 * lo pone la pantalla.
 */
export function useSlide(): number {
	const replaying = useReplay((s) => s.activa !== null);
	const ms = useReplay((s) => s.animarMs);
	const reduceMotion = useNoAnimations();
	return replaying && !reduceMotion ? ms : 0;
}

export type FlipOptions = {
	/** Otra duración (la repetición desliza más despacio que la partida). */
	duracion?: number;
	/** De qué escala es el sitio (`""`: el tablero grande). */
	ambito?: string;
	/**
	 * El sitio apuntado no caduca: en una repetición una carta puede llevar
	 * mucho quieta y su paso al cementerio también tiene que verse.
	 */
	sinCaducidad?: boolean;
};

export function useFlip(
	id: CardId,
	ref: RefObject<HTMLElement | null>,
	active: boolean,
	positionKey: unknown,
	{
		duracion: duration = DURATION,
		ambito: scope = "",
		sinCaducidad: noExpiry = false,
	}: FlipOptions = {},
) {
	useLayoutEffect(() => {
		const el = ref.current;
		if (!el) return;
		const r = el.getBoundingClientRect();
		const now = { x: r.left + r.width / 2, y: r.top + r.height / 2, t: performance.now() };
		const k = key(scope, id);
		const before = lastPositions.get(k);
		lastPositions.set(k, now);
		const dragTime = dragTimes.get(id);
		if (dragTime !== undefined) {
			if (now.t - dragTime <= DRAG_GRACE_MS) {
				dragTimes.delete(id);
				return;
			}
			dragTimes.delete(id);
		}
		if (!active || !before || (!noExpiry && now.t - before.t > EXPIRES_MS)) return;
		const dx = before.x - now.x;
		const dy = before.y - now.y;
		if (Math.abs(dx) < 2 && Math.abs(dy) < 2) return;
		el.animate([{ translate: `${dx}px ${dy}px` }, { translate: "0 0" }], {
			duration: duration,
			easing: duration === DURATION ? "cubic-bezier(.2,.8,.2,1)" : "ease-in-out",
		});
	}, [id, active, positionKey, ref, duration, scope, noExpiry]);
}

/** Apunta el sitio de una carta que se va a dejar de pintar (para la siguiente). */
export function trackElement(id: CardId, el: HTMLElement | null) {
	if (!el) return;
	const r = el.getBoundingClientRect();
	lastPositions.set(key("", id), {
		x: r.left + r.width / 2,
		y: r.top + r.height / 2,
		t: performance.now(),
	});
}
