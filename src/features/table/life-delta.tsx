import { useEffect, useRef, useState } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import { cn } from "@/lib/utils";
import { onEffect } from "./effects";
import { useNoAnimations } from "./fps";

/** How long a change from someone else stays in view. */
const SHOW_MS = 1200;

/**
 * The change that has just reached `player`'s life number from the table (a hit, a
 * life gain, a drain…): the sum while they keep coming, and it goes away by itself.
 * It only listens to the effects bus: it sends and changes nothing.
 */
export function useLifeDelta(player: PlayerId | null): { delta: number; key: number } | null {
	const [shown, setShown] = useState<{ delta: number; key: number } | null>(null);
	const sum = useRef(0);
	const key = useRef(0);
	const timer = useRef<number | null>(null);
	useEffect(() => {
		if (player === null) return;
		const off = onEffect((e) => {
			if (e.kind !== "life" || e.player !== player) return;
			sum.current += e.delta;
			key.current += 1;
			if (timer.current !== null) window.clearTimeout(timer.current);
			setShown(sum.current === 0 ? null : { delta: sum.current, key: key.current });
			timer.current = window.setTimeout(() => {
				timer.current = null;
				sum.current = 0;
				setShown(null);
			}, SHOW_MS);
		});
		return () => {
			off();
			if (timer.current !== null) window.clearTimeout(timer.current);
			timer.current = null;
			sum.current = 0;
		};
	}, [player]);
	return shown;
}

/** "−3" / "+2" as text: the true minus sign, like the rest of the table. */
export function signed(n: number): string {
	return `${n > 0 ? "+" : "−"}${Math.abs(n)}`;
}

/**
 * The pill with the change: red if it loses, green if it gains. `pending` is what
 * the person is typing and has not been sent yet (it stays still, while they press);
 * without it, what reaches this player from the table (it rises and fades; with
 * "Reduce animations" it appears and disappears without moving). It positions itself
 * above its container, which must be `relative`.
 */
export function LifeDelta({
	incoming,
	pending = 0,
	className,
}: {
	/** What `useLifeDelta` says for this player. */
	incoming: { delta: number; key: number } | null;
	pending?: number;
	className?: string;
}) {
	const calm = useNoAnimations();
	const value = pending !== 0 ? pending : (incoming?.delta ?? 0);
	if (value === 0) return null;
	const moves = pending === 0 && !calm;
	return (
		<span
			key={pending !== 0 ? "typing" : incoming?.key}
			role="status"
			className={cn(
				"pointer-events-none absolute inset-x-0 -top-5 z-10 mx-auto w-fit rounded-full px-1.5 py-0.5 text-[10px] leading-none font-bold text-white tabular-nums shadow",
				value < 0 ? "bg-rose-600" : "bg-emerald-600",
				moves && "[animation:life-delta_1200ms_ease-out_forwards]",
				className,
			)}
		>
			{signed(value)}
		</span>
	);
}

/** The same, for a place that only listens (the seat bar): it asks for the change itself. */
export function LifeDeltaOf({ player, className }: { player: PlayerId; className?: string }) {
	return <LifeDelta incoming={useLifeDelta(player)} className={className} />;
}

/** The color a number takes for a moment when its life changes: null, the usual one. */
export function lifeTone(delta: number | undefined): string | null {
	if (!delta) return null;
	return delta < 0 ? "text-rose-400" : "text-emerald-400";
}
