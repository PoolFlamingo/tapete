import { useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

/**
 * **A layer above the modals.** The table is its own stacking context
 * (`isolate`), so nothing inside it, however high its `z-index`, goes above a
 * dialog (which goes by portal to `body`, `z-50`). The large card views have to
 * be readable with a modal open: they are painted in a portal, in a fixed layer
 * covering just the table's area (the element containing them is measured), so
 * that their children are still positioned with `absolute` as if they were
 * inside it. The layer receives no pointer.
 */
export function TopLayer({ children }: { children: React.ReactNode }) {
	const marker = useRef<HTMLSpanElement>(null);
	const [stage, setStage] = useState<DOMRect | null>(null);
	useLayoutEffect(() => {
		const container = marker.current?.parentElement;
		if (!container) return;
		const measure = () => setStage(container.getBoundingClientRect());
		measure();
		const observer = new ResizeObserver(measure);
		observer.observe(container);
		window.addEventListener("resize", measure);
		return () => {
			observer.disconnect();
			window.removeEventListener("resize", measure);
		};
	}, []);
	return (
		<>
			<span ref={marker} hidden />
			{stage &&
				createPortal(
					<div
						className="pointer-events-none fixed z-60"
						style={{ left: stage.left, top: stage.top, width: stage.width, height: stage.height }}
					>
						{children}
					</div>,
					document.body,
				)}
		</>
	);
}
