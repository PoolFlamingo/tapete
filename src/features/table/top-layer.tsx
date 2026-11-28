import { useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

/**
 * **Una capa por encima de los modales.** La mesa es un contexto de apilado
 * propio (`isolate`), así que nada de lo que lleva dentro, por alto que sea su
 * `z-index`, pasa por encima de un diálogo (que va por portal a `body`, `z-50`).
 * Las vistas grandes de las cartas tienen que poder leerse con un modal
 * abierto: se pintan en un portal, en una capa fija que cubre justo el hueco
 * de la mesa (se mide el elemento que las contiene), de modo que sus hijos
 * siguen colocándose con `absolute` como si estuvieran dentro de ella. La capa
 * no recibe el puntero.
 */
export function TopLayer({ children }: { children: React.ReactNode }) {
	const marker = useRef<HTMLSpanElement>(null);
	const [stage, setStage] = useState<DOMRect | null>(null);
	useLayoutEffect(() => {
		const container = marker.current?.parentElement;
		if (!container) return;
		const measure = () => setStage(container.getBoundingClientRect());
		measure();
		const observer = new ResizeObserver(measure);
		observer.observe(container);
		window.addEventListener("resize", measure);
		return () => {
			observer.disconnect();
			window.removeEventListener("resize", measure);
		};
	}, []);
	return (
		<>
			<span ref={marker} hidden />
			{stage &&
				createPortal(
					<div
						className="pointer-events-none fixed z-60"
						style={{ left: stage.left, top: stage.top, width: stage.width, height: stage.height }}
					>
						{children}
					</div>,
					document.body,
				)}
		</>
	);
}
