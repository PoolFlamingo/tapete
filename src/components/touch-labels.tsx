import { useEffect } from "react";
import { PRESS_MS, PRESS_TOLERANCE } from "@/lib/long-press";

/**
 * On touch, long-pressing an icon-only button shows its name (its `aria-label`) in a small
 * label above it, as Android does: the Radix `Tooltip` does not appear on a tap and it is
 * the only way to know what it does. Mounted once in the shell. `native-tooltips.tsx`
 * already moves those buttons' `title` to `aria-label`.
 */
export function TouchLabels() {
	useEffect(() => {
		let timer: ReturnType<typeof setTimeout> | null = null;
		let remove: ReturnType<typeof setTimeout> | null = null;
		let label: HTMLDivElement | null = null;
		let x0 = 0;
		let y0 = 0;
		let swallowClick = false;

		const deletion = () => {
			if (remove) clearTimeout(remove);
			remove = null;
			label?.remove();
			label = null;
		};
		const stop = () => {
			if (timer) clearTimeout(timer);
			timer = null;
		};
		const onDown = (e: PointerEvent) => {
			stop();
			// A click that never arrived (the finger moved and it was a scroll) does not eat the next
			// tap.
			swallowClick = false;
			if (e.pointerType === "mouse" || !(e.target instanceof Element)) return;
			// Where long-pressing already does something (a menu, selecting), no other gesture is
			// mixed in.
			if (e.target.closest('[data-pulsacion-larga], [data-slot="context-menu-trigger"]')) return;
			const button = e.target.closest<HTMLElement>("button[aria-label], [role=button][aria-label]");
			const name = button?.getAttribute("aria-label");
			if (!button || !name || button.textContent?.trim()) return;
			x0 = e.clientX;
			y0 = e.clientY;
			timer = setTimeout(() => {
				timer = null;
				deletion();
				const r = button.getBoundingClientRect();
				const div = document.createElement("div");
				div.textContent = name;
				div.setAttribute("role", "tooltip");
				div.className =
					"pointer-events-none fixed z-[100] max-w-[80vw] -translate-x-1/2 -translate-y-full rounded-md bg-foreground px-2 py-1 text-xs text-background shadow-md";
				div.style.left = `${Math.min(Math.max(r.left + r.width / 2, 48), window.innerWidth - 48)}px`;
				div.style.top = `${Math.max(r.top - 6, 28)}px`;
				document.body.append(div);
				label = div;
				swallowClick = true;
				remove = setTimeout(deletion, 1800);
			}, PRESS_MS);
		};
		const onMove = (e: PointerEvent) => {
			if (timer && Math.hypot(e.clientX - x0, e.clientY - y0) > PRESS_TOLERANCE) {
				stop();
			}
		};
		const onCancelPress = () => {
			stop();
			swallowClick = false;
		};
		const onClickCapture = (e: MouseEvent) => {
			if (!swallowClick) return;
			swallowClick = false;
			e.preventDefault();
			e.stopPropagation();
		};
		document.addEventListener("pointerdown", onDown, { passive: true });
		document.addEventListener("pointermove", onMove, { passive: true });
		document.addEventListener("pointerup", stop, { passive: true });
		document.addEventListener("pointercancel", onCancelPress, { passive: true });
		document.addEventListener("click", onClickCapture, true);
		return () => {
			stop();
			deletion();
			document.removeEventListener("pointerdown", onDown);
			document.removeEventListener("pointermove", onMove);
			document.removeEventListener("pointerup", stop);
			document.removeEventListener("pointercancel", onCancelPress);
			document.removeEventListener("click", onClickCapture, true);
		};
	}, []);
	return null;
}
