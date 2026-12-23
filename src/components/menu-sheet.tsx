import { type ComponentProps, createContext, type ReactNode, useContext, useState } from "react";
import { Icon } from "@/components/icon";
import { Sheet } from "@/components/sheet";
import { Button } from "@/components/ui/button";
import { Dialog, DialogBody, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { cn } from "@/lib/utils";

/**
 * **The phone sheet pattern**, the same across the whole app: it slides up from the bottom,
 * with a 3 rem header (title on the left and the X on the right, always in the same place)
 * and below it a body that scrolls with the finger. A menu is a sheet with rows
 * (`MenuRow`); an options panel, a sheet with whatever it holds.
 *
 * It is rendered by `Sheet` (which is not touched): here only the header, the X and the body
 * are fixed so that they all look the same.
 */
export const MENU_SHEET_CLASSES = cn(
	"gap-0 p-0",
	// `DialogContent`'s X, centred in the header and the size of a button.
	"[&>[data-slot=dialog-close]]:top-1 [&>[data-slot=dialog-close]]:right-1 [&>[data-slot=dialog-close]]:flex [&>[data-slot=dialog-close]]:size-10 [&>[data-slot=dialog-close]]:items-center [&>[data-slot=dialog-close]]:justify-center [&>[data-slot=dialog-close]]:rounded-lg [&>[data-slot=dialog-close]]:opacity-100",
);

/** Closes a `MenuButton`'s sheet (`MenuRow` uses it when pressed). */
const CloseSheetContext = createContext<(() => void) | null>(null);

export function MenuSheet({
	isOpen,
	onClose,
	title,
	children,
	footer,
	className,
	bodyClassName,
	noFill: noPadding = false,
}: {
	isOpen: boolean;
	onClose: () => void;
	title: ReactNode;
	children: ReactNode;
	/** What stays fixed at the bottom (buttons), outside the scroll. */
	footer?: ReactNode;
	className?: string;
	bodyClassName?: string;
	/** Without the body's 1 rem padding (a list that adds its own). */
	noFill?: boolean;
}) {
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<Sheet
				unsavedChanges={false}
				aria-describedby={undefined}
				// No focus on open: the first button would show its tooltip on receiving it.
				onOpenAutoFocus={(e) => e.preventDefault()}
				className={cn(MENU_SHEET_CLASSES, className)}
			>
				<CloseSheetContext.Provider value={onClose}>
					<SheetHeader title={title} />
					<DialogBody className="mr-0" viewportClassName="pr-0">
						<div
							className={cn(
								"flex flex-col",
								noPadding ? "py-1" : "gap-4 p-4",
								!footer && "pb-[max(1rem,env(safe-area-inset-bottom))]",
								bodyClassName,
							)}
						>
							{children}
						</div>
					</DialogBody>
					{footer && (
						<div className="flex shrink-0 flex-col gap-2 border-t p-4 pb-[max(1rem,env(safe-area-inset-bottom))]">
							{footer}
						</div>
					)}
				</CloseSheetContext.Provider>
			</Sheet>
		</Dialog>
	);
}

/**
 * A sheet's header: 3 rem, the title on the left and room for the X (which
 * `MENU_SHEET_CLASSES` centres at its height). For sheets that do not use the whole
 * `MenuSheet` (a body with its own scroll).
 */
export function SheetHeader({
	title,
	description,
}: {
	title: ReactNode;
	/** For the screen reader (not visible). */
	description?: string;
}) {
	return (
		<div className="flex h-12 shrink-0 items-center border-b pr-12 pl-4">
			<DialogTitle className="min-w-0 truncate text-sm font-semibold">{title}</DialogTitle>
			{description && <DialogDescription className="sr-only">{description}</DialogDescription>}
		</div>
	);
}

/**
 * A menu row inside a `MenuSheet`: icon, text and, on the right, whatever is needed (a
 * count, a switch). Pressing it closes the sheet (unless `keep`).
 */
export function MenuRow({
	icon,
	text,
	onClick,
	destructive,
	disabled,
	isActive: active,
	keep: keepOpen = false,
	mark,
	extra,
	detail,
}: {
	icon?: string;
	text: ReactNode;
	/** What the tooltip says on desktop, below the text. */
	detail?: ReactNode;
	onClick: () => void;
	destructive?: boolean;
	disabled?: boolean;
	/** Selected (a sort order, a filter): in the app's colour. */
	isActive?: boolean;
	/** Do not close the sheet when pressed. */
	keep?: boolean;
	/** Something attached to the icon (the update dot). */
	mark?: ReactNode;
	extra?: ReactNode;
}) {
	const close = useContext(CloseSheetContext);
	return (
		<button
			type="button"
			disabled={disabled}
			onClick={() => {
				if (!keepOpen) close?.();
				onClick();
			}}
			className={cn(
				"flex min-h-11 w-full items-center gap-3 px-4 py-1 text-left text-sm active:bg-accent disabled:opacity-50",
				destructive && "text-destructive",
				active && "text-primary",
			)}
		>
			{icon && (
				<span className="relative shrink-0">
					<Icon
						icon={icon}
						className={cn("size-5", !destructive && !active && "text-muted-foreground")}
					/>
					{mark}
				</span>
			)}
			{detail ? (
				<span className="flex min-w-0 flex-1 flex-col">
					<span className="line-clamp-2">{text}</span>
					<span className="text-xs text-muted-foreground">{detail}</span>
				</span>
			) : (
				<span className="min-w-0 flex-1 line-clamp-2">{text}</span>
			)}
			{extra}
		</button>
	);
}

/**
 * The “⋯” of a phone bar: an icon button that opens a `MenuSheet` with the secondary
 * actions (`MenuRow`).
 */
export function MenuButton({
	label,
	title,
	children,
	icon = "lucide:more-horizontal",
	className,
}: {
	/** The button's `aria-label` (and what it shows on long press). */
	label: string;
	/** The sheet's title (by default, `label`). */
	title?: ReactNode;
	children: ReactNode;
	icon?: string;
	className?: string;
}) {
	const [isOpen, setIsOpen] = useState(false);
	return (
		<>
			<Button
				size="icon-sm"
				variant="ghost"
				aria-label={label}
				aria-haspopup="dialog"
				aria-expanded={isOpen}
				onClick={() => setIsOpen(true)}
				className={className}
			>
				<Icon icon={icon} />
			</Button>
			<MenuSheet isOpen={isOpen} onClose={() => setIsOpen(false)} title={title ?? label} noFill>
				{children}
			</MenuSheet>
		</>
	);
}

/** Closes the `MenuSheet` you are in (or nothing, outside one). */
function useCloseSheet(): () => void {
	const close = useContext(CloseSheetContext);
	return close ?? (() => {});
}

const ROW_CLASSES =
	"flex min-h-11 w-full items-center gap-3 px-4 text-left text-sm active:bg-accent disabled:opacity-50 [&_svg]:size-5 [&_svg]:shrink-0";

/**
 * The pieces of a Radix menu (`Item`, `Sub`, `CheckboxItem`…) rendered as `MenuSheet` rows,
 * so that the same menu opens as a sheet on a phone. A submenu unfolds below its row.
 * `onSelect` receives an event: with `preventDefault()` the sheet stays open (as in Radix).
 */
export function SheetItem({
	onSelect,
	variant,
	disabled,
	children,
}: {
	onSelect?: () => void;
	variant?: "default" | "destructive";
	disabled?: boolean;
	children: ReactNode;
}) {
	const close = useCloseSheet();
	return (
		<button
			type="button"
			disabled={disabled}
			onClick={() => {
				close();
				onSelect?.();
			}}
			className={cn(
				ROW_CLASSES,
				variant === "destructive" ? "text-destructive" : "[&_svg]:text-muted-foreground",
			)}
		>
			{children}
		</button>
	);
}

export function SheetSeparator() {
	return <div className="my-1 h-px bg-border" />;
}

const SubSheetOpenContext = createContext<[boolean, (v: boolean) => void]>([false, () => {}]);

export function SubSheet({ children }: { children: ReactNode }) {
	const state = useState(false);
	return <SubSheetOpenContext.Provider value={state}>{children}</SubSheetOpenContext.Provider>;
}

export function SubSheetRow({ children }: { children: ReactNode }) {
	const [isOpen, put] = useContext(SubSheetOpenContext);
	return (
		<button
			type="button"
			aria-expanded={isOpen}
			onClick={() => put(!isOpen)}
			className={cn(ROW_CLASSES, "[&_svg]:text-muted-foreground")}
		>
			{children}
			<Icon
				icon="lucide:chevron-right"
				className={cn("ml-auto transition-transform", isOpen && "rotate-90")}
			/>
		</button>
	);
}

export function SubSheetContent({ children }: { className?: string; children: ReactNode }) {
	const [isOpen] = useContext(SubSheetOpenContext);
	if (!isOpen) return null;
	return <div className="flex flex-col border-y bg-muted/30 py-1 pl-4">{children}</div>;
}

export function SheetCheckbox({
	checked,
	onSelect,
	among = false,
	children,
}: {
	/** Among rows with an icon: the check on the right and the row lit when on. */
	among?: boolean;
	checked?: boolean | "indeterminate";
	onSelect?: (e: Event) => void;
	children: ReactNode;
}) {
	const close = useCloseSheet();
	return (
		<button
			type="button"
			role="menuitemcheckbox"
			aria-checked={checked === "indeterminate" ? "mixed" : !!checked}
			onClick={() => {
				const e = new Event("select", { cancelable: true });
				onSelect?.(e);
				if (!e.defaultPrevented) close();
			}}
			className={cn(
				ROW_CLASSES,
				among &&
					(checked === true
						? "bg-primary/15 text-primary active:bg-primary/25"
						: "[&_svg]:text-muted-foreground"),
			)}
		>
			{among && children}
			<span
				className={cn(
					"flex size-5 shrink-0 items-center justify-center text-primary",
					among && "ml-auto",
				)}
			>
				{checked === true && <Icon icon="lucide:check" />}
				{checked === "indeterminate" && <Icon icon="lucide:minus" />}
			</span>
			{!among && children}
		</button>
	);
}

/** The one that goes among rows with an icon, in line with them (see `menu-toggle.tsx`). */
export function SheetToggle(props: ComponentProps<typeof SheetCheckbox>) {
	return <SheetCheckbox {...props} among />;
}
