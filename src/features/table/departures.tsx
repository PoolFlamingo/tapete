import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { ImageRef } from "@/bindings/ImageRef";
import type { CardExit } from "./card-changes";
import { MAX_CARDS, staggerDelay } from "./card-fx";
import { CardImage } from "./card-image";
import { onEffect } from "./effects";
import { useNoAnimations } from "./fps";

/**
 * **The cards that leave** (screen only). Of the ones that go to a pile only the top one is
 * painted, so after a board wipe one card slid to the graveyard and the other nine vanished. Each
 * of them leaves here a copy of what was seen, which flies to its zone and fades out. It lives
 * in the board and is thrown away with it; it is made from the effects bus, so undoing never
 * leaves one behind.
 */
const FLY_MS = 280;
/** Removed a bit after the last one arrives. */
const CLEAR_MS = 900;

type Departure = {
	key: string;
	image: ImageRef;
	/** Its center and size on the board, and whether it was tapped. */
	x: number;
	y: number;
	w: number;
	h: number;
	tapped: boolean;
	/** The center of its zone from there and its size, or `null` if it is not on this board. */
	to: { dx: number; dy: number; scale: number } | null;
	delay: number;
};

/** The place of the cards that leave: they are still painted when the event is announced. */
function measure(board: HTMLElement, left: CardExit[], at: number): Departure[] {
	const origin = board.getBoundingClientRect();
	const out: Omit<Departure, "delay">[] = [];
	const find = (attribute: string, value: string | CardId) =>
		board.querySelector<HTMLElement>(`[${attribute}="${value}"]`);
	for (const e of left) {
		const el = find("data-card", e.id);
		// The ones carried by hand are hidden in their old place: they were already seen going.
		if (!el || getComputedStyle(el).opacity === "0") continue;
		const r = el.getBoundingClientRect();
		const [x, y] = [r.left + r.width / 2, r.top + r.height / 2];
		const slot = e.to === null ? null : find("data-zone-slot", e.to)?.getBoundingClientRect();
		out.push({
			key: `${at}:${e.id}`,
			image: e.image,
			x: x - origin.left,
			y: y - origin.top,
			w: el.offsetWidth,
			h: el.offsetHeight,
			tapped: el.dataset.tapped !== undefined,
			to: slot
				? {
						dx: slot.left + slot.width / 2 - x,
						dy: slot.top + slot.height / 2 - y,
						scale: Math.min(1, slot.width / Math.max(1, el.offsetWidth)),
					}
				: null,
		});
	}
	out.sort((a, b) => a.x - b.x);
	const n = Math.min(out.length, MAX_CARDS);
	return out.slice(0, MAX_CARDS).map((d, i) => ({ ...d, delay: staggerDelay(i, n) }));
}

export function Departures({ board }: { board: RefObject<HTMLElement | null> }) {
	const calm = useNoAnimations();
	const [leaving, setLeaving] = useState<Departure[]>([]);
	useEffect(() => {
		if (calm) return;
		const timers = new Set<number>();
		const off = onEffect((e) => {
			if (e.kind !== "cards" || e.changes.left.length === 0 || !board.current) return;
			const fresh = measure(board.current, e.changes.left, performance.now());
			if (fresh.length === 0) return;
			setLeaving((l) => [...l, ...fresh]);
			const t = window.setTimeout(() => {
				timers.delete(t);
				setLeaving((l) => l.filter((d) => !fresh.includes(d)));
			}, CLEAR_MS);
			timers.add(t);
		});
		return () => {
			off();
			for (const t of timers) window.clearTimeout(t);
			setLeaving([]);
		};
	}, [calm, board]);
	return leaving.map((d) => <Leaving key={d.key} d={d} />);
}

function Leaving({ d }: { d: Departure }) {
	const ref = useRef<HTMLDivElement>(null);
	useLayoutEffect(() => {
		const turn = `rotate(${d.tapped ? 90 : 0}deg)`;
		const { dx, dy, scale } = d.to ?? { dx: 0, dy: 0, scale: 0.85 };
		const a = ref.current?.animate(
			[
				{ transform: `translate(0, 0) ${turn} scale(1)`, opacity: 1 },
				{ opacity: d.to ? 0.9 : 0.4, offset: 0.7 },
				{ transform: `translate(${dx}px, ${dy}px) rotate(0deg) scale(${scale})`, opacity: 0 },
			],
			{ duration: FLY_MS, delay: d.delay, easing: "cubic-bezier(.4,0,.5,1)", fill: "both" },
		);
		return () => a?.cancel();
	}, [d]);
	return (
		<div
			ref={ref}
			aria-hidden
			className="pointer-events-none absolute"
			style={{ left: d.x - d.w / 2, top: d.y - d.h / 2, width: d.w, height: d.h, zIndex: 8400 }}
		>
			<CardImage image={d.image} width={244} />
		</div>
	);
}
