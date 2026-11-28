import { lazy, Suspense, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";

/** The picker lives in its own chunk: it is downloaded the first time it is opened. */
const EmojiPicker = lazy(() => import("./emoji-picker"));

function Loading() {
	return (
		<div className="flex h-[435px] w-[352px] max-w-full items-center justify-center text-muted-foreground">
			<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
		</div>
	);
}

/**
 * **The chats' emoji button** (EmojiMart): on desktop and tablet it opens a `Popover` next
 * to the button; on a phone, a `MenuSheet` that slides up with the picker at full width (a
 * 352 px `Popover` does not fit in landscape with the keyboard, and phone menus slide up as
 * sheets).
 *
 * The chosen emoji is handed to `alElegir` (which inserts it where the cursor is,
 * `insertAtCursor`); the picker stays open on desktop so several can be added in a row, and
 * the phone sheet closes (it covers the field).
 */
export function EmojiButton({
	alElegir: onPick,
	disabled,
	size = "icon",
	variant = "outline",
}: {
	alElegir: (emoji: string) => void;
	disabled?: boolean;
	size?: "icon" | "icon-xs" | "icon-sm";
	variant?: "outline" | "ghost";
}) {
	const { t } = useLang();
	const { tamano: sizeClass } = useFormFactor();
	const [isOpen, setIsOpen] = useState(false);
	const label = t("Emojis");
	const button = (
		<Button
			size={size}
			variant={variant}
			disabled={disabled}
			aria-label={label}
			onClick={sizeClass === "movil" ? () => setIsOpen(true) : undefined}
		>
			<Icon icon="lucide:smile-plus" className="size-4" />
		</Button>
	);

	if (sizeClass === "movil") {
		return (
			<>
				{button}
				<MenuSheet
					abierta={isOpen}
					onCerrar={() => setIsOpen(false)}
					titulo={label}
					cuerpoClassName="p-2"
				>
					{isOpen && (
						<Suspense fallback={<Loading />}>
							<EmojiPicker
								ancho="lleno"
								alElegir={(e) => {
									onPick(e);
									setIsOpen(false);
								}}
							/>
						</Suspense>
					)}
				</MenuSheet>
			</>
		);
	}

	return (
		<Popover open={isOpen} onOpenChange={setIsOpen}>
			<WithTooltip content={label}>
				<PopoverTrigger asChild>{button}</PopoverTrigger>
			</WithTooltip>
			<PopoverContent
				side="top"
				align="end"
				// Without stealing focus from the field: that way the cursor stays where it was.
				onOpenAutoFocus={(e) => e.preventDefault()}
				onCloseAutoFocus={(e) => e.preventDefault()}
				// The chat gives focus back to the field after each emoji: that does not close the
				// picker (a click outside does), so several can be added in a row.
				onFocusOutside={(e) => e.preventDefault()}
				className="w-auto overflow-hidden p-0"
			>
				<Suspense fallback={<Loading />}>
					<EmojiPicker alElegir={onPick} />
				</Suspense>
			</PopoverContent>
		</Popover>
	);
}
