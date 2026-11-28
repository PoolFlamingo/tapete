import { createContext, useContext, useEffect, useState } from "react";

/**
 * **Only what is visible has images** (Pablo's request). Each page checks whether it touches the
 * viewport of the `ScrollArea` (plus one screen above and another below); if not, it keeps the
 * boxes and no `<img>`, so WebKit releases the bitmaps and Rust only processes what is visible.
 *
 * 🛑 The `root` is the VIEWPORT of the `ScrollArea`, not the document: the document never scrolls
 * and every page would “be visible”.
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
