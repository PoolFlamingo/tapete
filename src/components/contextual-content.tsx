import { type ComponentProps, useCallback, useRef } from "react";
import { ContextMenuContent } from "@/components/ui/context-menu";

/** Lo que se ignoran los punteros tras abrir el menú, en ms. */
const GRACE_MS = 250;

/**
 * `ContextMenuContent` que ignora el puntero justo después de abrirse.
 *
 * El menú sale bajo el cursor (y se desplaza para caber en la ventana), así que
 * al soltar el botón derecho que lo abrió la opción que quedó debajo recibe un
 * `pointerup` y Radix lo toma por un clic: ejecutaba una acción sin querer.
 * `components/ui/` es de solo lectura, por eso el envoltorio va aquí. El
 * teclado no se toca. Este componente se pinta con el menú cerrado (solo el
 * contenido de Radix espera a abrirse), así que la hora de apertura la marca
 * la referencia del nodo, que se pone al montarse el contenido.
 */
export function ContextualContent(props: ComponentProps<typeof ContextMenuContent>) {
	const openedAt = useRef(0);
	// Estable: una referencia nueva en cada pintado volvería a marcar la hora.
	const markOpened = useCallback((node: HTMLDivElement | null) => {
		if (node) openedAt.current = performance.now();
	}, []);
	const inGrace = () => performance.now() - openedAt.current < GRACE_MS;
	const block = (e: { stopPropagation: () => void; preventDefault: () => void }) => {
		if (!inGrace()) return;
		e.stopPropagation();
		e.preventDefault();
	};
	return (
		<ContextMenuContent
			{...props}
			ref={markOpened}
			onPointerUpCapture={(e) => {
				block(e);
				props.onPointerUpCapture?.(e);
			}}
			onClickCapture={(e) => {
				block(e);
				props.onClickCapture?.(e);
			}}
		/>
	);
}
