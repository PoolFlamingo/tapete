"use client";

import { Tooltip as TooltipPrimitive } from "radix-ui";
import type * as React from "react";

import { cn } from "@/lib/utils";

/**
 * The delay of ALL the app's tooltips, in ms: the mouse has to be over it for this long
 * before the bubble appears, and if it leaves earlier it does not appear (Radix cancels the
 * timer on leave). It is used by `TooltipProvider` (which sets it as default) and by
 * `NativeTooltips`, which opens its own by hand. **It is the only place where it is**:
 * `delayDuration` is not passed by hand anywhere else (Pablo, 2026-10-08).
 */
export const TOOLTIP_DELAY = 700;

function TooltipProvider({
	delayDuration = TOOLTIP_DELAY,
	// Radix lets the next tooltip open instantly if you reach it within 300 ms of the previous
	// one closing. Not here: always the same delay.
	skipDelayDuration = 0,
	...props
}: React.ComponentProps<typeof TooltipPrimitive.Provider>) {
	return (
		<TooltipPrimitive.Provider
			data-slot="tooltip-provider"
			delayDuration={delayDuration}
			skipDelayDuration={skipDelayDuration}
			{...props}
		/>
	);
}

function Tooltip({ ...props }: React.ComponentProps<typeof TooltipPrimitive.Root>) {
	return <TooltipPrimitive.Root data-slot="tooltip" {...props} />;
}

function TooltipTrigger({ ...props }: React.ComponentProps<typeof TooltipPrimitive.Trigger>) {
	return <TooltipPrimitive.Trigger data-slot="tooltip-trigger" {...props} />;
}

/** Escapes we have already forwarded ourselves: they are not forwarded again. */
const forwardedEscapes = new WeakSet<Event>();

/** What may be BELOW a tooltip and want to close with Escape. */
const CLOSABLE_LAYERS = '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]';

/**
 * 🛑 **A tooltip does not keep Escape for itself** (2026-10-01).
 *
 * Radix registers the tooltip as one more layer and only the topmost one handles Escape: with
 * a tooltip open over a modal, the first press closed the tooltip and the modal stayed
 * there —you had to press twice. A tooltip is not something you “close”: it goes away by
 * itself when the mouse leaves.
 *
 * The tooltip layer cannot be taken out of the Radix stack, so the equivalent is done: the
 * tooltip closes as always and, **as soon as it has really disappeared** (it stays in the
 * stack while its exit animation lasts), the same Escape is dispatched again for the layer
 * below. Only if there is one below: with a tooltip over a normal screen, Escape stays where
 * it was. And the forwarded one is marked so it is not forwarded again.
 */
function forwardEscape(e: KeyboardEvent) {
	if (forwardedEscapes.has(e)) return;
	if (!document.querySelector(CLOSABLE_LAYERS)) return;
	let attempts = 0;
	const launch = () => {
		if (document.querySelector('[data-slot="tooltip-content"]') && attempts++ < 60) {
			requestAnimationFrame(launch);
			return;
		}
		const replacement = new KeyboardEvent("keydown", {
			key: "Escape",
			code: "Escape",
			bubbles: true,
			cancelable: true,
		});
		forwardedEscapes.add(replacement);
		document.dispatchEvent(replacement);
	};
	requestAnimationFrame(launch);
}

function TooltipContent({
	className,
	sideOffset = 0,
	children,
	onEscapeKeyDown,
	...props
}: React.ComponentProps<typeof TooltipPrimitive.Content>) {
	return (
		<TooltipPrimitive.Portal>
			<TooltipPrimitive.Content
				data-slot="tooltip-content"
				sideOffset={sideOffset}
				onEscapeKeyDown={(e) => {
					onEscapeKeyDown?.(e);
					if (!e.defaultPrevented) forwardEscape(e);
				}}
				className={cn(
					// Theme tokens: the bg-popover / text-popover-foreground pair ALWAYS contrasts (light in
					// light mode with dark text, dark in dark mode with light text). It cannot invert and stays
					// in tune with the app.
					"z-50 w-fit origin-(--radix-tooltip-content-transform-origin) animate-in rounded-md",
					"border border-border bg-popover text-popover-foreground",
					"px-3 py-1.5 text-xs text-balance shadow-md",
					"fade-in-0 zoom-in-95",
					"data-[side=bottom]:slide-in-from-top-2 data-[side=left]:slide-in-from-right-2",
					"data-[side=right]:slide-in-from-left-2 data-[side=top]:slide-in-from-bottom-2",
					"data-[state=closed]:animate-out data-[state=closed]:fill-mode-forwards data-[state=closed]:fade-out-0 data-[state=closed]:zoom-out-95",
					className,
				)}
				{...props}
			>
				{children}
				<TooltipPrimitive.Arrow className="z-50 size-2.5 translate-y-[calc(-50%_-_2px)] rotate-45 rounded-[2px] border-r border-b border-border bg-popover fill-popover" />
			</TooltipPrimitive.Content>
		</TooltipPrimitive.Portal>
	);
}

export { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger };
