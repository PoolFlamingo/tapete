import { useLayoutEffect, useRef, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { ENLARGE_PANEL_WIDTH, MOBILE_ENLARGE_MARGIN, mobileEnlargedSize } from "./enlarge";

/** El tamaño del hueco de la mesa (la capa que lo cubre), al día al girar el teléfono. */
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
 * **La carta en grande en un móvil** (la vista grande y la del fantasma): la carta
 * entera dentro de la pantalla, a su proporción y sin recortar (`lecturaMovil`), y
 * la X **fuera** de la carta, para que no tape el título. De lado, la carta va de
 * arriba abajo en el lado contrario a donde se tocó (`aLaIzquierda`) y la X y el
 * panel de estado, a su lado, hacia el centro; de pie, la carta va arriba a lo
 * ancho y la X y el panel, debajo.
 *
 * `cara(ancho, alto)` pinta cada cara al tamaño dado; `panel`, el panel de estado.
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
			aria-label={t("Cerrar")}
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
						// Tocar la carta grande la cierra, y el toque no sigue: debajo están «Pasar
						// turno», la vida o la biblioteca, que harían algo sin querer.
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
