import { type RefObject, useEffect, useRef } from "react";

/** Lo que se espera a que el contenido de la vista sea lo bastante alto, en ms. */
const RESTORE_WINDOW_MS = 2000;

const VIEWPORT = '[data-slot="scroll-area-viewport"]';

function viewports(root: HTMLElement) {
	return Array.from(root.querySelectorAll<HTMLElement>(VIEWPORT));
}

/**
 * Recuerda el scroll de cada vista (Deck, Diseñar, Biblioteca) y lo devuelve al
 * volver a ella.
 *
 * Cambiar de vista desmonta la anterior, así que su scroll se perdía. No se
 * mantienen montadas y ocultas: `display: none` también reinicia el scroll, y
 * la vista previa y el diseñador seguirían trabajando por debajo. En su lugar
 * se apunta cada `ScrollArea` de la vista (por su orden dentro de ella) al
 * moverse, y al volver se repone en cuanto el contenido da de sí (las listas y
 * la vista previa llegan después del primer pintado). Si el usuario toca la
 * rueda, el teclado o el ratón antes, se deja de reponer.
 */
export function useScrollPerView(view: string, root: RefObject<HTMLElement | null>) {
	const saved = useRef(new Map<string, Map<number, number>>());

	useEffect(() => {
		const main = root.current;
		if (!main) return;
		const onScroll = (e: Event) => {
			const el = e.target;
			if (!(el instanceof HTMLElement) || !el.matches(VIEWPORT)) return;
			const i = viewports(main).indexOf(el);
			if (i < 0) return;
			let positions = saved.current.get(view);
			if (!positions) {
				positions = new Map();
				saved.current.set(view, positions);
			}
			positions.set(i, el.scrollTop);
		};
		// `scroll` no sube por el DOM: se escucha en la fase de captura.
		main.addEventListener("scroll", onScroll, true);

		const pending = new Map(saved.current.get(view));
		let stopped = false;
		let frame = 0;
		const stop = () => {
			stopped = true;
		};
		const eventNames = ["wheel", "pointerdown", "keydown"] as const;
		for (const name of eventNames) main.addEventListener(name, stop, { passive: true });
		const startTime = performance.now();
		const restore = () => {
			if (stopped || pending.size === 0) return;
			const all = viewports(main);
			for (const [i, top] of pending) {
				const v = all[i];
				if (v && v.scrollHeight - v.clientHeight >= top - 1) {
					v.scrollTop = top;
					pending.delete(i);
				}
			}
			if (pending.size > 0 && performance.now() - startTime < RESTORE_WINDOW_MS) {
				frame = requestAnimationFrame(restore);
			}
		};
		if (pending.size > 0) frame = requestAnimationFrame(restore);

		return () => {
			cancelAnimationFrame(frame);
			main.removeEventListener("scroll", onScroll, true);
			for (const name of eventNames) main.removeEventListener(name, stop);
		};
	}, [view, root]);
}
