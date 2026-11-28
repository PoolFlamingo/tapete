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
				"[[data-tactil]_&]:w-2 [[data-tactil]_&]:after:w-8 [[data-tactil]_&]:aria-[orientation=horizontal]:h-2 [[data-tactil]_&]:aria-[orientation=horizontal]:w-full [[data-tactil]_&]:aria-[orientation=horizontal]:after:h-8 [[data-tactil]_&]:aria-[orientation=horizontal]:after:w-full [[data-tactil]_&>div]:h-8 [[data-tactil]_&>div]:w-5",
				className,
			)}
			{...props}
		/>
	);
}
