import { useEffect, useMemo } from "react";
import { createPortal } from "react-dom";
import { Icon } from "@/components/icon";
import { registerBack } from "@/lib/back";
import { RING_BUTTON, ringButtons, ringCenter } from "./radial";

export type RingAction = {
	id: string;
	icon: string;
	/** What it does, for the screen reader and the long press on it. */
	label: string;
	run: () => void;
};

/**
 * The ring that opens around the finger on a long press over a card: each button does what its
 * entry of the card menu does. Tapping outside, or "back", closes it. It sits above the table
 * (`z` over the hand curtain) and is cut to fit on the screen.
 */
export function RadialMenu({
	at,
	actions,
	onClose,
}: {
	at: { x: number; y: number };
	actions: RingAction[];
	onClose: () => void;
}) {
	const viewport = { w: window.innerWidth, h: window.innerHeight };
	const center = useMemo(() => ringCenter(at, viewport), [at.x, at.y, viewport.w, viewport.h]);
	const spots = ringButtons(center, actions.length);
	useEffect(() => registerBack(() => (onClose(), true)), [onClose]);
	return createPortal(
		<div
			className="fixed inset-0 z-[9500] touch-none bg-black/35"
			onPointerDown={(e) => {
				if (e.target === e.currentTarget) onClose();
			}}
			data-radial
		>
			{actions.map((a, i) => {
				const p = spots[i];
				if (!p) return null;
				return (
					<button
						key={a.id}
						type="button"
						aria-label={a.label}
						onClick={() => {
							onClose();
							a.run();
						}}
						className="absolute flex items-center justify-center rounded-full border border-white/25 bg-card text-foreground shadow-xl active:scale-95"
						style={{
							width: RING_BUTTON,
							height: RING_BUTTON,
							left: p.x - RING_BUTTON / 2,
							top: p.y - RING_BUTTON / 2,
						}}
					>
						<Icon icon={a.icon} className="size-5" />
					</button>
				);
			})}
		</div>,
		document.body,
	);
}
