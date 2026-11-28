import { createContext, useContext, useEffect, useState } from "react";

/**
 * **Solo lo que se ve tiene imágenes** (petición de Pablo). Cada página mira
 * si toca el viewport del `ScrollArea` (más una pantalla por arriba y otra
 * por abajo); si no, se queda con las cajas y sin `<img>`, así WebKit suelta
 * los mapas de bits y Rust solo procesa lo visible.
 *
 * 🛑 El `root` es el VIEWPORT del `ScrollArea`, no el documento: el
 * documento no se desplaza nunca y todas las páginas «se verían».
 */
export const ScrollRootContext = createContext<HTMLElement | null>(null);

export function useVisible(el: HTMLElement | null): boolean {
	const root = useContext(ScrollRootContext);
	const [visible, setVisible] = useState(false);
	useEffect(() => {
		if (!el || !root) return;
		const obs = new IntersectionObserver(
			(entries) => {
				for (const e of entries) setVisible(e.isIntersecting);
			},
			{ root: root, rootMargin: "100% 0px" },
		);
		obs.observe(el);
		return () => obs.disconnect();
	}, [el, root]);
	return visible;
}
