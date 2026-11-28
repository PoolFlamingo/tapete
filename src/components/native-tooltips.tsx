/**
 * **Ningún `title` nativo llega a pintarse.** Red de seguridad para toda la
 * ventana: cualquier elemento que aparezca con atributo `title` —escrito a
 * mano, puesto por una librería, o que venga dentro del HTML de la
 * documentación— lo pierde en el acto y su texto se enseña con el `Tooltip`
 * de la casa, el mismo componente y el mismo retardo que el resto.
 *
 * 🛑 Por qué hace falta, además de no escribirlos: el tooltip nativo en la
 * ventana de Linux (WebKitGTK) lo pinta GTK con los colores del tema del
 * sistema —en el Mint de Pablo, un rectángulo morado sin bordes redondos—, así
 * que se lee como si fuera de otra aplicación. Se barrieron todos a mano el
 * 25/09/2026 y al día siguiente ya habían vuelto cuatro (26/09/2026, Pablo:
 * «haz algo para que de forma programática todos se conviertan
 * automáticamente nada más aparezcan»). Esta pieza es la mitad de ese
 * «algo»; la otra es `scripts/sin-title-nativo.mjs`, que no deja escribirlos
 * (va en `npm run check` y en el pre-commit).
 *
 * Cómo funciona:
 *
 * - Un `MutationObserver` sobre el `body` mira atributos `title` y nodos
 *   nuevos. Al ver uno, lo mueve a `data-titulo-nativo` —el navegador ya no
 *   tiene nada que enseñar— y, si el elemento se quedaba sin nombre accesible
 *   (un botón con solo un icono), lo pasa también a `aria-label`.
 * - React no se entera ni le importa: compara contra sus props, no contra el
 *   DOM. Si el valor cambia, lo vuelve a escribir y el observador lo vuelve a
 *   mover.
 * - Un solo `Tooltip` para toda la app, abierto a mano: su disparador es un
 *   `span` invisible con posición fija encima del elemento que tiene el ratón.
 *   Así el globo es EXACTAMENTE el de `components/ui/tooltip.tsx`, con su
 *   flecha, sus colores y su animación.
 *
 * Coste: el observador corre en microtareas agrupadas y solo busca `[title]`
 * dentro de lo que acaba de entrar. Al hacer scroll en una tabla virtualizada
 * eso son unas pocas filas, sin tocar el resto del documento (ver
 * `judlex-scroll-webkitgtk` en la memoria del proyecto).
 *
 * Excepciones: `iframe`/`frame`, donde `title` es el nombre accesible del
 * marco y no un tooltip (`visor-entregable.tsx`).
 */

import { useEffect, useRef, useState } from "react";

import { TOOLTIP_DELAY, Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

const ATTRIBUTE = "data-titulo-nativo";
const EXCEPTIONS = new Set(["IFRAME", "FRAME"]);

/** Quita el `title` de UN elemento y lo guarda donde el navegador no lo ve. */
function disableTitle(el: Element) {
	if (EXCEPTIONS.has(el.tagName)) return;
	const text = el.getAttribute("title");
	if (text === null) return;
	el.removeAttribute("title");
	if (!text.trim()) return;
	el.setAttribute(ATTRIBUTE, text);
	if (
		!el.hasAttribute("aria-label") &&
		!el.hasAttribute("aria-labelledby") &&
		!el.textContent?.trim()
	) {
		el.setAttribute("aria-label", text);
	}
	if (import.meta.env.DEV) {
		// Para que se note programando: cada uno de estos es un `title` que
		// alguien escribió y que debería ser un `<Tooltip>` de verdad.
		console.warn("[tooltips-nativos] `title` convertido en Tooltip:", text, el);
	}
}

/** Él mismo y todo lo que lleva dentro. */
function disableTitlesInTree(root: Element) {
	disableTitle(root);
	for (const el of root.querySelectorAll("[title]")) disableTitle(el);
}

interface ActiveTooltip {
	el: Element;
	texto: string;
	caja: DOMRect;
}

export function NativeTooltips() {
	const [active, setActive] = useState<ActiveTooltip | null>(null);
	const pending = useRef<number | null>(null);
	const current = useRef<Element | null>(null);

	// 1) Que no quede ni uno en el DOM.
	useEffect(() => {
		disableTitlesInTree(document.body);
		const observer = new MutationObserver((changes) => {
			for (const c of changes) {
				if (c.type === "attributes") {
					disableTitle(c.target as Element);
					continue;
				}
				for (const node of c.addedNodes) {
					if (node.nodeType === Node.ELEMENT_NODE) disableTitlesInTree(node as Element);
				}
			}
		});
		observer.observe(document.body, {
			subtree: true,
			childList: true,
			attributes: true,
			attributeFilter: ["title"],
		});
		return () => observer.disconnect();
	}, []);

	// 2) Enseñar su texto con el Tooltip de la casa.
	useEffect(() => {
		const cancelPending = () => {
			if (pending.current !== null) {
				window.clearTimeout(pending.current);
				pending.current = null;
			}
		};
		const close = () => {
			cancelPending();
			current.current = null;
			setActive(null);
		};
		const onEnter = (e: PointerEvent) => {
			const destination = e.target instanceof Element ? e.target : null;
			const el = destination?.closest(`[${ATTRIBUTE}]`) ?? null;
			if (el === current.current) return;
			close();
			if (!el) return;
			current.current = el;
			pending.current = window.setTimeout(() => {
				pending.current = null;
				const text = el.getAttribute(ATTRIBUTE);
				if (!text || !el.isConnected || current.current !== el) return;
				setActive({ el, texto: text, caja: el.getBoundingClientRect() });
			}, TOOLTIP_DELAY);
		};
		// Salir de la ventana: el `pointerover` del siguiente elemento no llega.
		const onLeave = (e: PointerEvent) => {
			if (e.relatedTarget === null) close();
		};
		document.addEventListener("pointerover", onEnter, { passive: true });
		document.addEventListener("pointerout", onLeave, { passive: true });
		// Como el Tooltip de Radix: se va al pulsar, al hacer scroll o al perder
		// la ventana el foco. Con la caja fija, si no se fuera se quedaría
		// flotando donde ya no está su elemento.
		document.addEventListener("pointerdown", close, { passive: true });
		window.addEventListener("scroll", close, { capture: true, passive: true });
		window.addEventListener("blur", close);
		return () => {
			cancelPending();
			document.removeEventListener("pointerover", onEnter);
			document.removeEventListener("pointerout", onLeave);
			document.removeEventListener("pointerdown", close);
			window.removeEventListener("scroll", close, { capture: true });
			window.removeEventListener("blur", close);
		};
	}, []);

	const bounds = active?.caja;
	return (
		<Tooltip
			open={active !== null}
			onOpenChange={(isOpen) => {
				if (!isOpen) {
					current.current = null;
					setActive(null);
				}
			}}
		>
			<TooltipTrigger asChild>
				<span
					aria-hidden
					style={{
						position: "fixed",
						left: bounds?.left ?? 0,
						top: bounds?.top ?? 0,
						width: bounds?.width ?? 0,
						height: bounds?.height ?? 0,
						pointerEvents: "none",
					}}
				/>
			</TooltipTrigger>
			<TooltipContent className="max-w-96">{active?.texto}</TooltipContent>
		</Tooltip>
	);
}
