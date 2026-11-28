import type { ComponentProps, ReactNode } from "react";
import { TouchHelp } from "@/components/touch-help";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";

type TooltipProps = Omit<ComponentProps<typeof WithTooltip>, "className">;

/**
 * A `WithTooltip` whose text is real information (an explanation, a warning): on desktop it
 * is the usual tooltip (the wrapper is `display: contents`, it changes nothing in the layout)
 * and on touch, where the Radix `Tooltip` does not appear on a tap, it puts next to it the
 * `TouchHelp` “ⓘ” with the same text.
 *
 * NOT for icon-only buttons: their name goes in `aria-label` and `touch-labels.tsx` shows it
 * on long press.
 */
export function WithHelp({
	content,
	children,
	className,
	ayuda: help,
	claseAyuda: helpClassName,
	...tooltip
}: TooltipProps & {
	/** Wrapper classes on touch (on desktop it is `contents`). */
	className?: string;
	/** The “ⓘ” text, if it is not the same as the tooltip's. */
	ayuda?: ReactNode;
	/** Classes of the “ⓘ” (e.g. bigger next to a button). */
	claseAyuda?: string;
}) {
	const text = help ?? content;
	return (
		<span
			className={cn(
				"contents [[data-tactil]_&]:inline-flex [[data-tactil]_&]:items-center [[data-tactil]_&]:gap-1",
				className,
			)}
		>
			<WithTooltip content={content} {...tooltip}>
				{children}
			</WithTooltip>
			{text ? <TouchHelp className={helpClassName}>{text}</TouchHelp> : null}
		</span>
	);
}
