import { type RefObject, useEffect, useRef } from "react";

/** How long to wait for the view content to be tall enough, in ms. */
const RESTORE_WINDOW_MS = 2000;

const VIEWPORT = '[data-slot="scroll-area-viewport"]';

function viewports(root: HTMLElement) {
	return Array.from(root.querySelectorAll<HTMLElement>(VIEWPORT));
}

/**
 * Remembers the scroll of each view (Deck, Design, Library) and restores it on coming back.
 *
 * Switching view unmounts the previous one, so its scroll was lost. They are not kept mounted and
 * hidden: `display: none` also resets the scroll, and the preview and the designer would keep
 * working underneath. Instead, each `ScrollArea` of the view is noted (by its order within it) as
 * it moves, and on coming back it is restored as soon as the content is tall enough (lists and the
 * preview arrive after the first paint). If the user touches the wheel, the keyboard or the mouse
 * before that, restoring stops.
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
		// `scroll` does not bubble up the DOM: it is listened to in the capture phase.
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
