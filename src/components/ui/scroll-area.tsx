import { ScrollArea as ScrollAreaPrimitive } from "radix-ui";
import * as React from "react";
import { cn } from "@/lib/utils";

/**
 * The `ScrollArea` children, handed through context to the inside of the viewport. See
 * `ScrollArea`, below, for why.
 */
const ViewportChildrenContext = React.createContext<React.ReactNode>(null);

function ViewportContent() {
	return <>{React.useContext(ViewportChildrenContext)}</>;
}

/** Two `style` objects with the same properties and the same values. */
function sameStyle(a: React.CSSProperties | undefined, b: React.CSSProperties | undefined) {
	if (a === b) return true;
	if (!a || !b) return false;
	const keys = Object.keys(a) as (keyof React.CSSProperties)[];
	if (keys.length !== Object.keys(b).length) return false;
	return keys.every((k) => a[k] === b[k]);
}

function ScrollArea({
	className,
	children,
	type = "scroll",
	viewportClassName,
	viewportStyle,
	onViewportChange,
	...props
}: React.ComponentProps<typeof ScrollAreaPrimitive.Root> & {
	/**
	 * Classes for the VIEWPORT, which is the element that clips and scrolls.
	 *
	 * 🛑 A `max-height` on the root limits NOTHING: the root does not clip and the viewport is
	 * `h-full`, which against a parent with automatic height is “auto”. The content grew and was
	 * painted outside the card, with no scrollbar. It happened three times with the Performance
	 * table (2026-08-13/14). Every height cap goes here.
	 */
	viewportClassName?: string;
	/** Same as `viewportClassName`, for values that are not a class (24rem, %…). */
	viewportStyle?: React.CSSProperties;
	/**
	 * Hands the viewport's real DOM node (the one that scrolls) to whoever asks for it from
	 * outside —today `Table` uses it for virtualised tables (`useTablaVirtualizada` needs the
	 * real scroll element, not a made-up one). See plan `20260819 - virtualizacion-filas-tablas`.
	 */
	onViewportChange?: (el: HTMLDivElement | null) => void;
}) {
	const setViewportRef = React.useCallback(
		(el: HTMLDivElement | null) => {
			onViewportChange?.(el);
		},
		[onViewportChange],
	);

	// 🛑 **The Radix viewport does NOT re-render when the children change.**
	//
	// `ScrollAreaPrimitive.Viewport` renders next to itself a `<style>` with
	// `dangerouslySetInnerHTML={{ __html: "…" }}`, and that object is new on every render.
	// React 19 compares the object, not the text, so on EVERY render of the viewport it writes
	// that style sheet's `innerHTML` again. In Chrome it does not matter; in WebKitGTK (the
	// JUDLEX window on Linux) changing a style sheet forces a style recalculation of the WHOLE
	// document: ~50 ms every time. And the viewport re-rendered whenever what is inside it
	// re-rendered —in a virtualised table, every row that comes in while scrolling. That was the
	// wheel stutter in Clasificados and the one on the first notch after a pause in the rest of
	// the app (Claudio, 2026-09-26; measured in WebKitGTK 2.52 with a `MutationObserver` on that
	// `<style>`).
	//
	// That is why the viewport is created only once (`useMemo`) with a fixed child,
	// `ViewportContent`, which reads the real children through context: when they change, that
	// child re-renders and not the viewport or its `<style>`. For the `useMemo` to hold, `style`
	// is compared by value —`Table` passes a new object on every render— and the class is a
	// string.
	const styleRef = React.useRef(viewportStyle);
	if (!sameStyle(styleRef.current, viewportStyle)) styleRef.current = viewportStyle;
	const stableViewportStyle = styleRef.current;
	// 🛑 `relative` on the viewport, and it is not decoration (2026-10-12). What is absolutely
	// positioned inside —the hidden `<input>`s Radix puts next to each `Checkbox` in a form, for
	// instance— took the ROOT as its reference, which does not clip: they did not scroll with
	// the list and lengthened the scroll of whatever was outside. In “Add a provider”, with
	// NVIDIA's 80 models, the dialog body measured 1,188 px of content and 2,500 of scroll: a
	// huge empty gap below. With the viewport as reference, absolute elements live inside what
	// scrolls.
	const viewportClasses = cn(
		"relative size-full rounded-[inherit] transition-[color,box-shadow] outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-1",
		viewportClassName,
	);
	const viewport = React.useMemo(
		() => (
			<ScrollAreaPrimitive.Viewport
				ref={setViewportRef}
				data-slot="scroll-area-viewport"
				style={stableViewportStyle}
				className={viewportClasses}
			>
				<ViewportContent />
			</ScrollAreaPrimitive.Viewport>
		),
		[setViewportRef, stableViewportStyle, viewportClasses],
	);

	return (
		<ScrollAreaPrimitive.Root
			data-slot="scroll-area"
			type={type}
			className={cn("relative", className)}
			{...props}
		>
			<ViewportChildrenContext.Provider value={children}>
				{viewport}
			</ViewportChildrenContext.Provider>
			{/* Both scrollbars go HERE, siblings of the viewport. Radix hides them
			          by itself when there is nothing to scroll on that axis. Before, `Table`
			          passed the horizontal one as a child, and a `ScrollArea` child
			          ends up INSIDE the viewport —that is, inside what scrolls:
			          a scrollbar travelling with the content it was supposed to govern. */}
			<ScrollBar />
			<ScrollBar orientation="horizontal" />
			<ScrollAreaPrimitive.Corner />
		</ScrollAreaPrimitive.Root>
	);
}

function ScrollBar({
	className,
	orientation = "vertical",
	...props
}: React.ComponentProps<typeof ScrollAreaPrimitive.ScrollAreaScrollbar>) {
	return (
		// 🛑 `forceMount`: the scrollbar stays mounted and is hidden with CSS. With `type="scroll"`
		// Radix UNMOUNTED it 600 ms after stopping and mounted it again on the first movement.
		// Mounting or unmounting it changes a state of the Radix root (which scrollbar there is),
		// that changes the context, the viewport re-renders and rewrites its `<style>` (see
		// `ScrollArea`, above): in WebKitGTK, a style recalculation of the whole document on the
		// first wheel notch after each pause. Measured in WebKitGTK 2.52: ~120 ms of frame on that
		// notch without this, ~35 ms with it (Claudio, 2026-09-26). Hidden, it does not receive the
		// mouse, just as when it was not mounted.
		<ScrollAreaPrimitive.ScrollAreaScrollbar
			data-slot="scroll-area-scrollbar"
			orientation={orientation}
			forceMount
			className={cn(
				"flex touch-none p-px transition-[color,background-color,border-color,opacity] duration-150 select-none data-[state=hidden]:pointer-events-none data-[state=hidden]:opacity-0",
				orientation === "vertical" && "h-full w-1.5 border-l border-l-transparent",
				orientation === "horizontal" && "h-1.5 flex-col border-t border-t-transparent",
				className,
			)}
			{...props}
		>
			<ScrollAreaPrimitive.ScrollAreaThumb
				data-slot="scroll-area-thumb"
				className="relative flex-1 rounded-full"
			/>
		</ScrollAreaPrimitive.ScrollAreaScrollbar>
	);
}

export { ScrollArea, ScrollBar };
