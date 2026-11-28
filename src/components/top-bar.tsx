import type { ComponentProps, ReactNode } from "react";
import { cn } from "@/lib/utils";

/**
 * **The top bar of a phone screen**, the same on all of them: 3 rem tall, the title on the
 * left (truncated if it does not fit) and the actions on the right as icon buttons
 * (`size="icon-sm"`, with `aria-label`), the main one with text and the secondary ones in a
 * “⋯” (`MenuButton`). It never spills over the side: the title shrinks and the actions do
 * not.
 */
export function TopBar({
	titulo: title,
	inicio: start,
	children,
	className,
	...props
}: {
	titulo?: ReactNode;
	/** What goes before the title (an icon, a button). */
	inicio?: ReactNode;
	/** The actions, on the right. */
	children?: ReactNode;
} & ComponentProps<"div">) {
	return (
		<div
			className={cn(
				"flex h-12 min-w-0 shrink-0 items-center gap-1 border-b bg-background px-2",
				className,
			)}
			{...props}
		>
			{start}
			{title != null && (
				<h2 className="min-w-0 flex-1 truncate px-1 text-sm font-semibold">{title}</h2>
			)}
			{children && <div className="ml-auto flex shrink-0 items-center gap-1">{children}</div>}
		</div>
	);
}
