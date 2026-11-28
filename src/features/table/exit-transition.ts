import { useEffect, useRef, useState } from "react";
import { useUi } from "@/stores/ui-store";

/** Lo que duran las entradas y salidas de las barras de la mesa, en ms (`duration-200`). */
export const EXIT_DURATION = 200;

/**
 * **Montar con salida animada.** Algo que se esconde sigue montado lo que dura
 * su animación de salida (`saliendo`) y después se quita. `animar` solo es
 * cierto tras un cambio: lo que ya estaba al abrir la mesa no entra animado.
 * Con «Reducir animaciones» se quita al momento y sin animación.
 */
export function useExitTransition(visible: boolean): {
	montado: boolean;
	saliendo: boolean;
	animar: boolean;
} {
	const reduceMotion = useUi((s) => s.mesa.reducirAnimaciones);
	const [mounted, setMounted] = useState(visible);
	const [animate, setAnimate] = useState(false);
	const before = useRef(visible);
	useEffect(() => {
		if (before.current === visible) return;
		before.current = visible;
		setAnimate(!reduceMotion);
		if (visible || reduceMotion) {
			setMounted(visible);
			return;
		}
		const t = window.setTimeout(() => setMounted(false), EXIT_DURATION);
		return () => window.clearTimeout(t);
	}, [visible, reduceMotion]);
	return {
		montado: mounted || visible,
		saliendo: !visible && mounted,
		animar: animate && !reduceMotion,
	};
}
