import type { ComponentProps } from "react";
import { ResizableHandle } from "@/components/ui/resizable";
import { cn } from "@/lib/utils";

/**
 * The separator between panels (`ResizableHandle`), thicker for fingers: on touch it
 * measures 8 px visibly, with a 32 px grab zone, and the knob grows. With a mouse it is the
 * usual one. `components/ui/` is not touched.
 */
export function ResizeHandle({ className, ...props }: ComponentProps<typeof ResizableHandle>) {
	return (
		<ResizableHandle
			className={cn(
				"[[data-touch]_&]:w-2 [[data-touch]_&]:after:w-8 [[data-touch]_&]:aria-[orientation=horizontal]:h-2 [[data-touch]_&]:aria-[orientation=horizontal]:w-full [[data-touch]_&]:aria-[orientation=horizontal]:after:h-8 [[data-touch]_&]:aria-[orientation=horizontal]:after:w-full [[data-touch]_&>div]:h-8 [[data-touch]_&>div]:w-5",
				className,
			)}
			{...props}
		/>
	);
}
