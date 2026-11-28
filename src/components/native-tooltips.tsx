/**
 * **No native `title` ever gets painted.** A safety net for the whole window: any element
 * that appears with a `title` attribute —handwritten, added by a library, or coming inside
 * the documentation HTML— loses it on the spot and its text is shown with the house
 * `Tooltip`, the same component and the same delay as everything else.
 *
 * 🛑 Why it is needed, besides not writing them: the native tooltip in the Linux window
 * (WebKitGTK) is painted by GTK with the system theme's colours —on Pablo's Mint, a purple
 * rectangle without rounded corners—, so it reads as if it belonged to another application.
 * They were all swept by hand on 2026-09-25 and by the next day four had come back
 * (2026-09-26, Pablo: “do something so that they are all converted programmatically and
 * automatically as soon as they appear”). This piece is half of that “something”; the other
 * is `scripts/sin-title-nativo.mjs`, which does not let them be written (it runs in
 * `npm run check` and in the pre-commit).
 *
 * How it works:
 *
 * - A `MutationObserver` on the `body` watches `title` attributes and new nodes. When it
 *   sees one, it moves it to `data-titulo-nativo` —the browser no longer has anything to
 *   show— and, if the element was left without an accessible name (an icon-only button), it
 *   copies it to `aria-label` too.
 * - React neither notices nor cares: it compares against its props, not against the DOM. If
 *   the value changes, it writes it again and the observer moves it again.
 * - A single `Tooltip` for the whole app, opened by hand: its trigger is an invisible `span`
 *   with fixed position on top of the element under the mouse. So the bubble is EXACTLY the
 *   one from `components/ui/tooltip.tsx`, with its arrow, its colours and its animation.
 *
 * Cost: the observer runs in batched microtasks and only looks for `[title]` inside what has
 * just come in. When scrolling a virtualised table that is a few rows, without touching the
 * rest of the document (see `judlex-scroll-webkitgtk` in the project memory).
 *
 * Exceptions: `iframe`/`frame`, where `title` is the frame's accessible name and not a
 * tooltip (`visor-entregable.tsx`).
 */

import { useEffect, useRef, useState } from "react";

import { TOOLTIP_DELAY, Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

const ATTRIBUTE = "data-titulo-nativo";
const EXCEPTIONS = new Set(["IFRAME", "FRAME"]);

/** Removes the `title` from ONE element and keeps it where the browser does not see it. */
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
		// So that it gets noticed while programming: each of these is a `title` that someone
		// wrote and that should be a real `<Tooltip>`.
		console.warn("[native-tooltips] `title` converted into a Tooltip:", text, el);
	}
}

/** Itself and everything inside it. */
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

	// 1) Leave not a single one in the DOM.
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

	// 2) Show its text with the house Tooltip.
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
		// Leaving the window: the next element's `pointerover` never arrives.
		const onLeave = (e: PointerEvent) => {
			if (e.relatedTarget === null) close();
		};
		document.addEventListener("pointerover", onEnter, { passive: true });
		document.addEventListener("pointerout", onLeave, { passive: true });
		// Like the Radix Tooltip: it goes away on press, on scroll or when the window loses
		// focus. With the fixed box, if it did not go away it would be left floating where its
		// element no longer is.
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
