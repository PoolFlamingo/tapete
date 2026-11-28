import { useLayoutEffect, useRef, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { ENLARGE_PANEL_WIDTH, MOBILE_ENLARGE_MARGIN, mobileEnlargedSize } from "./enlarge";

/** The size of the table's area (the layer covering it), updated when the phone is rotated. */
function useSpaceSize(ref: React.RefObject<HTMLDivElement | null>): { w: number; h: number } {
	const [v, setV] = useState(() => ({ w: window.innerWidth, h: window.innerHeight }));
	useLayoutEffect(() => {
		const el = ref.current;
		if (!el) return;
		const measure = () => {
			const r = el.getBoundingClientRect();
			if (r.width > 0 && r.height > 0) setV({ w: r.width, h: r.height });
		};
		measure();
		const ro = new ResizeObserver(measure);
		ro.observe(el);
		return () => ro.disconnect();
	}, [ref]);
	return v;
}

/**
 * **The enlarged card on a phone** (the large view and the ghost's): the whole
 * card inside the screen, at its aspect ratio and uncropped
 * (`mobileEnlargedSize`), and the X **outside** the card, so that it does not
 * cover the title. Sideways, the card goes top to bottom on the side opposite to
 * where it was tapped (`aLaIzquierda`) and the X and the status panel, beside
 * it, towards the center; upright, the card goes at the top across the width and
 * the X and the panel, underneath.
 *
 * `cara(i, width, height)` paints each face at the given size; `panel`, the status panel.
 */
export function MobileEnlargedCard({
	caras: faces,
	cara: face,
	panel,
	aLaIzquierda: onLeft,
	onCerrar: onClose,
}: {
	caras: number;
	cara: (i: number, width: number, height: number) => React.ReactNode;
	panel?: React.ReactNode;
	aLaIzquierda: boolean;
	onCerrar: () => void;
}) {
	const { t } = useLang();
	const space = useRef<HTMLDivElement>(null);
	const v = useSpaceSize(space);
	const horizontal = v.w >= v.h;
	const { ancho: width, alto: height } = mobileEnlargedSize(
		v.w,
		v.h,
		horizontal,
		faces,
		panel != null,
	);
	const m = MOBILE_ENLARGE_MARGIN;
	const close = (
		<Button
			size="icon"
			variant="secondary"
			onPointerDown={(e) => e.stopPropagation()}
			onClick={onClose}
			aria-label={t("Close")}
			data-lee-cierra=""
			className="pointer-events-auto shrink-0 rounded-full shadow-lg"
		>
			<Icon icon="lucide:x" className="size-5" />
		</Button>
	);
	return (
		<div ref={space} className="pointer-events-none absolute inset-0 z-[8000]">
			<div
				className={cn(
					"pointer-events-none absolute flex gap-2",
					horizontal ? (onLeft ? "flex-row" : "flex-row-reverse") : "flex-col",
				)}
				style={
					horizontal
						? { top: m, ...(onLeft ? { left: m } : { right: m }) }
						: { top: m, left: m, right: m }
				}
			>
				<div className={cn("flex gap-2", !horizontal && "justify-center")}>
					{Array.from({ length: faces }, (_, i) => (
						// Tapping the large card closes it, and the tap goes no further: underneath are "Pass
						// turn", life or the library, which would do something by accident.
						<div
							key={i}
							data-lee-cierra=""
							onPointerDown={(e) => e.stopPropagation()}
							onClick={(e) => {
								e.stopPropagation();
								onClose();
							}}
							className="pointer-events-auto shrink-0 overflow-hidden rounded-carta shadow-2xl"
							style={{ width: width, height: height }}
						>
							{face(i, width, height)}
						</div>
					))}
				</div>
				<div
					className={cn(
						"flex min-w-0 gap-2",
						horizontal ? "flex-col" : "flex-row items-start",
						horizontal && !onLeft && "items-end",
					)}
					style={horizontal && panel ? { width: ENLARGE_PANEL_WIDTH } : undefined}
				>
					{close}
					{panel && (
						<div
							className="min-w-0 flex-1 overflow-hidden"
							style={{ maxHeight: horizontal ? v.h - 2 * m - 52 : 120 }}
						>
							{panel}
						</div>
					)}
				</div>
			</div>
		</div>
	);
}
