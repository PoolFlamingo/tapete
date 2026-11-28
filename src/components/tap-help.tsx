import type { ReactElement, ReactNode } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";

/**
 * What `WithTooltip` does with a mouse (a hint on hover) and, with a finger, a `Popover` on
 * tapping the same element, because the Radix `Tooltip` does not appear on a tap. For marks
 * and icons without an action of their own that carry real information (whose commander
 * damage it is, who is watching the game…); a button with its own action carries the name
 * in `aria-label` (`touch-labels.tsx` shows it on long press), and a setting's long help,
 * `TouchHelp`.
 */
export function TapHelp({
	ayuda: help,
	children,
	side = "top",
}: {
	ayuda: ReactNode;
	children: ReactElement;
	side?: "top" | "right" | "bottom" | "left";
}) {
	const { tactil: isTouch } = useFormFactor();
	if (!isTouch) {
		return (
			<WithTooltip content={help} side={side}>
				{children}
			</WithTooltip>
		);
	}
	return (
		<Popover>
			<PopoverTrigger asChild>{children}</PopoverTrigger>
			<PopoverContent side={side} className="w-auto max-w-64 p-2 text-xs">
				{help}
			</PopoverContent>
		</Popover>
	);
}
