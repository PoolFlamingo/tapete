import { useEffect, useRef, useState } from "react";
import { isTextField, visibleHeight } from "./height";

/**
 * Para la pantalla de Diseñar del móvil: el alto que se ve del contenedor
 * (`ref`, que ocupa el sitio y tiene su alto) y si se está escribiendo en un
 * campo. Con el teclado abierto el alto se recorta al viewport visual y el
 * campo enfocado se trae a la vista. Fuera del móvil no se usa (`activo`
 * falso) y no se escucha nada.
 */
export function useVisibleHeight(active: boolean) {
	const ref = useRef<HTMLDivElement>(null);
	const [height, setHeight] = useState<number | null>(null);
	const [typing, setTyping] = useState(false);

	useEffect(() => {
		const el = ref.current;
		if (!active || !el) return;
		const vv = window.visualViewport;
		const measure = () => {
			setHeight(
				visibleHeight({
					contenedor: el.clientHeight,
					arriba: el.getBoundingClientRect().top,
					visualAlto: vv?.height ?? window.innerHeight,
					visualArriba: vv?.offsetTop ?? 0,
				}),
			);
		};
		// El campo enfocado se trae a la vista cuando el teclado acaba de salir.
		const scrollToField = () => {
			const a = document.activeElement;
			if (a instanceof HTMLElement && el.contains(a) && isTextField(a)) {
				a.scrollIntoView({ block: "center", behavior: "smooth" });
			}
		};
		// Pasar de un campo a otro no debe encoger y estirar la carta.
		let end: number | undefined;
		const onFocusField = (e: FocusEvent) => {
			window.clearTimeout(end);
			if (e.target instanceof HTMLElement && isTextField(e.target)) setTyping(true);
		};
		const onBlurField = () => {
			window.clearTimeout(end);
			end = window.setTimeout(() => setTyping(false), 150);
		};
		measure();
		const ro = new ResizeObserver(measure);
		ro.observe(el);
		const onVisualChange = () => {
			measure();
			scrollToField();
		};
		vv?.addEventListener("resize", onVisualChange);
		vv?.addEventListener("scroll", measure);
		window.addEventListener("resize", measure);
		el.addEventListener("focusin", onFocusField);
		el.addEventListener("focusout", onBlurField);
		return () => {
			window.clearTimeout(end);
			ro.disconnect();
			vv?.removeEventListener("resize", onVisualChange);
			vv?.removeEventListener("scroll", measure);
			window.removeEventListener("resize", measure);
			el.removeEventListener("focusin", onFocusField);
			el.removeEventListener("focusout", onBlurField);
		};
	}, [active]);

	return { ref, alto: height, escribiendo: typing };
}
