import { useEffect, useRef, useState } from "react";
import { useUi } from "@/stores/ui-store";

/** How long the entrances and exits of the table bars last, in ms (`duration-200`). */
export const EXIT_DURATION = 200;

/**
 * **Mount with an animated exit.** Something that is hidden stays mounted for as
 * long as its exit animation lasts (`saliendo`) and is then removed. `animar` is
 * only true after a change: what was already there when opening the table does
 * not come in animated. With "Reduce animations" it is removed at once and
 * without animation.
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
