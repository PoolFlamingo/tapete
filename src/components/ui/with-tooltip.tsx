"use client";

import type { ReactElement, ReactNode } from "react";

import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

/**
 * ⚠️ COMPOSITION RULE — read before nesting it with another Radix *Trigger.
 *
 * `WithTooltip` already renders `<TooltipTrigger asChild>{children}</TooltipTrigger>`
 * internally. When combining it with another Radix `*Trigger asChild`
 * (DropdownMenuTrigger, PopoverTrigger, SheetTrigger, DialogTrigger, AccordionTrigger,
 * etc.), the tooltip HAS to be the OUTER wrapper, never the inner one. The other trigger
 * expects its direct child to be a DOM-aware element (a Button, an <a>...); a React
 * component like `WithTooltip` breaks the `Slot`'s merging of refs/handlers and the
 * dropdown/popover stops opening.
 *
 *   ❌ Broken:                        ✅ Correct:
 *   <DropdownMenu>                   <DropdownMenu>
 *     <DropdownMenuTrigger asChild>    <WithTooltip content="…">
 *       <WithTooltip content="…">         <DropdownMenuTrigger asChild>
 *         <Button>…</Button>                <Button>…</Button>
 *       </WithTooltip>                    </DropdownMenuTrigger>
 *     </DropdownMenuTrigger>           </WithTooltip>
 *   </DropdownMenu>                  </DropdownMenu>
 */
interface WithTooltipProps {
	/** Tooltip content. If nullish or an empty string, the wrapper renders the children untouched. */
	content: ReactNode;
	children: ReactElement;
	side?: "top" | "right" | "bottom" | "left";
	align?: "start" | "center" | "end";
	/** Forces the tooltip off (e.g. while a parent is loading). */
	disabled?: boolean;
	className?: string;
}

export function WithTooltip({
	content,
	children,
	side = "top",
	align = "center",
	disabled,
	className,
}: WithTooltipProps) {
	if (disabled || content == null || content === "" || content === false) {
		return children;
	}
	return (
		<Tooltip>
			<TooltipTrigger asChild>{children}</TooltipTrigger>
			<TooltipContent side={side} align={align} className={className}>
				{content}
			</TooltipContent>
		</Tooltip>
	);
}
