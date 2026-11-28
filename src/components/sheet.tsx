import type { ComponentProps } from "react";
import { DialogContent } from "@/components/ui/dialog";
import { cn } from "@/lib/utils";

/**
 * A panel that slides up from the bottom (or comes in from the right, on tablet) for menus
 * and panels on a phone. It is a `DialogContent` with a different placement, so it is used
 * inside a `Dialog` and inherits everything: focus, `Esc`, Android's “back” button (closes
 * the top layer, `lib/back.ts`) and the question on leaving if something has been typed.
 */
export function Sheet({
	lado: side = "abajo",
	className,
	...props
}: ComponentProps<typeof DialogContent> & { lado?: "abajo" | "derecha" }) {
	return (
		<DialogContent
			className={cn(
				side === "abajo"
					? "top-auto bottom-0 left-0 w-full max-w-none max-h-[85dvh] translate-x-0 translate-y-0 rounded-b-none rounded-t-[14px] border-x-0 border-b-0 pb-[max(1.5rem,env(safe-area-inset-bottom))] data-[state=closed]:slide-out-to-bottom data-[state=open]:slide-in-from-bottom data-[state=closed]:zoom-out-100 data-[state=open]:zoom-in-100"
					: "top-0 right-0 left-auto h-dvh w-[min(26rem,100%)] max-w-none max-h-none translate-x-0 translate-y-0 rounded-r-none pt-[max(1.5rem,env(safe-area-inset-top))] data-[state=closed]:slide-out-to-right data-[state=open]:slide-in-from-right data-[state=closed]:zoom-out-100 data-[state=open]:zoom-in-100",
				className,
			)}
			{...props}
		/>
	);
}
