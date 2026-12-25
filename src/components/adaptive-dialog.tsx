import type { ComponentProps } from "react";
import { DialogContent } from "@/components/ui/dialog";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";

/**
 * How a dialog looks on a phone: full screen, with the safe areas, the 44 px close X at the
 * top right (level with the title), the title not running into it, and the footer buttons
 * stacked and stuck to the bottom, with the main one —the last— at the very bottom.
 */
export const MOBILE_CLASSES = cn(
	// With the phone in landscape the width is already `sm:`: the caller's `sm:max-w-*`
	// classes are overridden too.
	"sm:max-w-none md:max-w-none lg:max-w-none xl:max-w-none 2xl:max-w-none",
	"top-0 left-0 h-dvh w-full max-w-none max-h-none translate-x-0 translate-y-0 rounded-none border-0 px-4 pt-[max(1rem,env(safe-area-inset-top))] pb-[max(1rem,env(safe-area-inset-bottom))] data-[state=closed]:zoom-out-100 data-[state=open]:zoom-in-100",
	// `DialogContent`'s close X: 44 px, level with the first line.
	"[&>[data-slot=dialog-close]]:top-[calc(max(1rem,env(safe-area-inset-top))_-_0.75rem)] [&>[data-slot=dialog-close]]:right-1 [&>[data-slot=dialog-close]]:flex [&>[data-slot=dialog-close]]:size-11 [&>[data-slot=dialog-close]]:items-center [&>[data-slot=dialog-close]]:justify-center",
	"[&_[data-slot=dialog-header]]:pr-11 [&_[data-slot=dialog-header]]:text-left",
	"[&_[data-slot=dialog-footer]]:mt-auto [&_[data-slot=dialog-footer]]:flex-col [&_[data-slot=dialog-footer]]:items-stretch [&_[data-slot=dialog-footer]]:justify-end",
);

/**
 * The last element of a dialog that was going to have the focus. A field with `autoFocus` asks for
 * it on mounting, and if a menu is still closing, Radix takes it back in the `focusout`, before the
 * field has even had it: this is the only trace left of who asked.
 */
let askedFor: HTMLElement | null = null;

function remember(to: EventTarget | null) {
	if (!(to instanceof HTMLElement) || to.getAttribute("role") === "dialog") return;
	if (to.closest("[role=dialog]")) askedFor = to;
}

if (typeof document !== "undefined") {
	document.addEventListener("focusout", (e) => remember(e.relatedTarget), true);
	document.addEventListener("focusin", (e) => remember(e.target), true);
}

/**
 * The usual `DialogContent` on desktop and tablet, and full screen on a phone (with the safe
 * areas). Dialogs use it instead of calling `DialogContent` directly; `components/ui/` is
 * not touched.
 *
 * `compact`: a notice of a few lines that on a phone stays as a centred card (as wide as
 * the screen) instead of filling it.
 *
 * With a finger the focus stays on the dialog itself: Radix gives it to the first field, and the
 * keyboard then covers what one came to see (sideways, all of it). A dialog that is only for typing
 * asks for it with `autoFocus` on its field, which still works: also when it is opened from a menu,
 * which until it is gone takes the focus back (the field that asked for it is remembered here).
 */
export function AdaptiveDialog({
	className,
	compact = false,
	...props
}: ComponentProps<typeof DialogContent> & { compact?: boolean }) {
	const { size: sizeClass, touch } = useFormFactor();
	return (
		<DialogContent
			className={cn(className, sizeClass === "phone" && !compact && MOBILE_CLASSES)}
			onOpenAutoFocus={(e) => {
				const dialog = e.currentTarget as HTMLElement | null;
				if (askedFor && dialog?.contains(askedFor)) {
					e.preventDefault();
					askedFor.focus();
					if (askedFor instanceof HTMLInputElement) askedFor.select();
					return;
				}
				if (!touch) return;
				e.preventDefault();
				dialog?.focus();
			}}
			{...props}
		/>
	);
}
