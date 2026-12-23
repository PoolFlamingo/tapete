import type { ComponentProps } from "react";
import { ContextMenuCheckboxItem } from "@/components/ui/context-menu";
import { DropdownMenuCheckboxItem } from "@/components/ui/dropdown-menu";
import { cn } from "@/lib/utils";

/**
 * A row of a menu that is turned on and off, **among rows with an icon**. shadcn's checkbox row
 * keeps a gap on the left for its check, so its icon and its text fell out of line with the
 * others. Here the icon goes where everyone's does, the check on the right (where the submenu
 * arrows are) and, on, the row is lit with the theme's primary colour. In a menu where every row
 * is a checkbox (languages, tags…) shadcn's is still the one.
 */
function toggleClasses(on: boolean): string {
	return cn(
		"pr-8 pl-2 [&>span:first-child]:right-2 [&>span:first-child]:left-auto",
		on
			? "bg-primary/15 text-primary focus:bg-primary/25 focus:text-primary"
			: "[&_svg:not([class*='text-'])]:text-muted-foreground",
	);
}

export function ContextMenuToggleItem({
	className,
	...props
}: ComponentProps<typeof ContextMenuCheckboxItem>) {
	return (
		<ContextMenuCheckboxItem
			className={cn(toggleClasses(props.checked === true), className)}
			{...props}
		/>
	);
}

export function DropdownMenuToggleItem({
	className,
	...props
}: ComponentProps<typeof DropdownMenuCheckboxItem>) {
	return (
		<DropdownMenuCheckboxItem
			className={cn(toggleClasses(props.checked === true), className)}
			{...props}
		/>
	);
}
