import type { ComponentProps } from "react";
import { useCallback, useLayoutEffect, useRef } from "react";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { cn } from "@/lib/utils";

/**
 * A `ToggleGroup` for options with long texts: **in one row if they all fit, and otherwise all of
 * them in a column**, one per row. 🛑 Never split in two rows (`flex-wrap`): a joined control
 * broken in the middle has loose corners and frames, and no longer reads as a single choice.
 *
 * Whether they fit depends on the language, on the size each option shows and on the width of the
 * dialog, so it is measured: always as a row, whatever it is showing now, and before painting. Its
 * column look is in `index.css` (`data-stacked`). Without `flex-wrap`, `flex-col` or widths on the
 * items.
 */
export function StackingToggleGroup({ className, ...props }: ComponentProps<typeof ToggleGroup>) {
	const ref = useRef<HTMLDivElement>(null);

	const fit = useCallback(() => {
		const group = ref.current;
		const last = group?.lastElementChild;
		if (!group || !last || group.clientWidth === 0) return;
		group.removeAttribute("data-stacked");
		const room = group.getBoundingClientRect().right;
		group.toggleAttribute("data-stacked", last.getBoundingClientRect().right > room + 0.5);
	}, []);

	// On every render: the texts may have changed (another language, a size that arrives).
	useLayoutEffect(fit);
	useLayoutEffect(() => {
		if (!ref.current) return;
		const observer = new ResizeObserver(fit);
		observer.observe(ref.current);
		// The first texts can be measured with another font, before the app's own arrives.
		document.fonts?.addEventListener("loadingdone", fit);
		return () => {
			observer.disconnect();
			document.fonts?.removeEventListener("loadingdone", fit);
		};
	}, [fit]);

	return (
		<ToggleGroup
			ref={ref}
			data-stacking=""
			// Its own content does not count for the width of whoever holds it (inside a `ScrollArea`,
			// a table would grow to fit the row and nothing would ever be too wide).
			className={cn("w-0 min-w-full", className)}
			{...props}
		/>
	);
}
