import { type ComponentProps, useCallback, useRef } from "react";
import { ContextMenuContent } from "@/components/ui/context-menu";

/** How long pointers are ignored after the menu opens, in ms. */
const GRACE_MS = 250;

/**
 * A `ContextMenuContent` that ignores the pointer right after opening.
 *
 * The menu appears under the cursor (and moves to fit in the window), so when the right
 * button that opened it is released, the option that ended up underneath gets a
 * `pointerup` and Radix takes it for a click: it ran an action unintentionally.
 * `components/ui/` is read-only, which is why the wrapper lives here. The keyboard is not
 * touched. This component renders with the menu closed (only the Radix content waits to
 * open), so the opening time is recorded by the node's ref, which is set when the content
 * mounts.
 */
export function ContextualContent(props: ComponentProps<typeof ContextMenuContent>) {
	const openedAt = useRef(0);
	// Stable: a new ref on every render would record the time again.
	const markOpened = useCallback((node: HTMLDivElement | null) => {
		if (node) openedAt.current = performance.now();
	}, []);
	const inGrace = () => performance.now() - openedAt.current < GRACE_MS;
	const block = (e: { stopPropagation: () => void; preventDefault: () => void }) => {
		if (!inGrace()) return;
		e.stopPropagation();
		e.preventDefault();
	};
	return (
		<ContextMenuContent
			{...props}
			ref={markOpened}
			onPointerUpCapture={(e) => {
				block(e);
				props.onPointerUpCapture?.(e);
			}}
			onClickCapture={(e) => {
				block(e);
				props.onClickCapture?.(e);
			}}
		/>
	);
}
