import { useEffect } from "react";

const FRAME_TAGS = new Set(["IFRAME", "EMBED", "OBJECT"]);

/**
 * **So `Esc` does not get lost inside a viewer** (Pablo, 2026-10-02).
 *
 * A PDF `<embed>` or an `<iframe>` is another document: when you click inside it, it keeps
 * the focus and ITS keys no longer reach this page, so the dialog's `Esc` stops working
 * “until you click on the modal, outside the viewer”.
 *
 * A key pressed inside the viewer cannot be heard, but we can know WHEN it has taken the
 * focus (the window loses focus and the active element is the frame) and give it back as soon
 * as the pointer leaves it. While the pointer is over the PDF the focus is its own —the
 * arrows, `Ctrl+F` and the viewer's own search box keep working; as soon as it moves to the
 * title, the edge or the footer of the dialog, `Esc` closes it again, without clicking.
 *
 * Inside a frame the pointer generates no events here: any movement that reaches the dialog is
 * already outside it.
 */
export function useFrameFocus(el: HTMLElement | null) {
	useEffect(() => {
		if (!el) return;
		let frame: HTMLElement | null = null;

		const onWindowBlur = () => {
			// The active element is updated right after the `blur`.
			window.setTimeout(() => {
				const a = document.activeElement;
				frame = a instanceof HTMLElement && FRAME_TAGS.has(a.tagName) && el.contains(a) ? a : null;
			}, 0);
		};
		const onPointerReturn = (ev: Event) => {
			if (!frame) return;
			if (ev.target === frame || frame.contains(ev.target as Node)) return;
			const m = frame;
			frame = null;
			m.blur();
			el.focus({ preventScroll: true });
		};

		window.addEventListener("blur", onWindowBlur);
		el.addEventListener("pointermove", onPointerReturn);
		el.addEventListener("pointerdown", onPointerReturn);
		return () => {
			window.removeEventListener("blur", onWindowBlur);
			el.removeEventListener("pointermove", onPointerReturn);
			el.removeEventListener("pointerdown", onPointerReturn);
		};
	}, [el]);
}
