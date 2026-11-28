import { useEffect, useRef, useState } from "react";
import { isTextField, visibleHeight } from "./height";

/**
 * For the mobile Design screen: the visible height of the container (`ref`, which takes the space
 * and has its height) and whether a field is being typed into. With the keyboard open the height is
 * cut down to the visual viewport and the focused field is brought into view. Not used outside
 * mobile (`active` false) and nothing is listened to.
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
		// The focused field is brought into view once the keyboard has finished coming up.
		const scrollToField = () => {
			const a = document.activeElement;
			if (a instanceof HTMLElement && el.contains(a) && isTextField(a)) {
				a.scrollIntoView({ block: "center", behavior: "smooth" });
			}
		};
		// Moving from one field to another must not shrink and stretch the card.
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
