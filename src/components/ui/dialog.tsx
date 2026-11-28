"use client";

import { XIcon } from "lucide-react";
import { Dialog as DialogPrimitive } from "radix-ui";
import * as React from "react";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { type DialogExit, DialogExitContext } from "@/components/ui/dialog-exit";
import { Form } from "@/components/ui/form";
import { ScrollArea } from "@/components/ui/scroll-area";
import { useFrameFocus } from "@/hooks/use-frame-focus";
import { cn } from "@/lib/utils";

function Dialog({ ...props }: React.ComponentProps<typeof DialogPrimitive.Root>) {
	return <DialogPrimitive.Root data-slot="dialog" {...props} />;
}

function DialogTrigger({ ...props }: React.ComponentProps<typeof DialogPrimitive.Trigger>) {
	return <DialogPrimitive.Trigger data-slot="dialog-trigger" {...props} />;
}

function DialogPortal({ ...props }: React.ComponentProps<typeof DialogPrimitive.Portal>) {
	return <DialogPrimitive.Portal data-slot="dialog-portal" {...props} />;
}

/**
 * A button that closes the dialog. It goes through the same question as the X and the
 * backdrop: if something is in progress or something has been typed, it asks first (see
 * `DialogContent`).
 */
function DialogClose({ onClick, ...props }: React.ComponentProps<typeof DialogPrimitive.Close>) {
	const dialogExit = React.useContext(DialogExitContext);
	return (
		<DialogPrimitive.Close
			data-slot="dialog-close"
			onClick={(e) => {
				onClick?.(e);
				if (!e.defaultPrevented && dialogExit?.hayQuePreguntar()) {
					e.preventDefault();
					dialogExit.pedirSalida(dialogExit.cerrar);
				}
			}}
			{...props}
		/>
	);
}

// ─── Leaving a dialog ────────────────────────────────────────────────────────
//
// 🛑 **A dialog with something in progress, or something typed, does not close abruptly**
// (Pablo, 2026-10-12: “it cannot be closed with a backdrop just like that, nor with the "x",
// nor with a cancel, because it can interrupt and break the process. A warning dialog must
// appear and interrupt it properly if the user accepts”; and “if it has any kind of data
// filled in, the same […] in all the app's modals”).
//
// There are four ways out and they all go through here: `Esc`, a click on the backdrop, the
// X and the exit buttons (`DialogCancelar`, `DialogClose`). If the form's action is working
// (any `Form` inside), or there is a declared job (`ocupado`, `useDialogJob`), it asks
// whether to interrupt it; if something has been typed, whether to leave without saving.
// On “yes”, the action receives the stop signal (`AbortSignal`, its second argument) and
// the dialog closes the way it was going to close.
//
// What closes because it FINISHED —the action calls `onCerrar` on save— does not go through
// here: it is the parent's state, not the person leaving.

/**
 * **A dialog's exit button** (“Cancel”, “Close”, “Back”). It is a `Button` that, before doing
 * its thing, asks whether something is in progress or something has been typed. It is not
 * disabled while the action works: it is precisely the way to interrupt it.
 */
function DialogCancel({ onClick, ...props }: React.ComponentProps<typeof Button>) {
	const dialogExit = React.useContext(DialogExitContext);
	return (
		<Button
			type="button"
			variant="outline"
			data-salida-dialogo=""
			onClick={(e) => {
				if (!dialogExit) {
					onClick?.(e);
					return;
				}
				dialogExit.pedirSalida(() => onClick?.(e));
			}}
			{...props}
		/>
	);
}

/** The question before leaving. */
function ConfirmExit({
	abierta: isOpen,
	enCurso: inProgress,
	onSeguir: onStay,
	onSalir: onLeave,
}: {
	abierta: boolean;
	enCurso: boolean;
	onSeguir: () => void;
	onSalir: () => void;
}) {
	const { t } = useLang();
	return (
		<DialogPrimitive.Root open={isOpen} onOpenChange={(o) => !o && onStay()}>
			<DialogPortal>
				<DialogOverlay />
				<DialogPrimitive.Content
					data-slot="dialog-content"
					data-confirmar-salida=""
					className="fixed top-[50%] left-[50%] z-50 flex w-[calc(100%-2rem)] max-w-md translate-x-[-50%] translate-y-[-50%] flex-col gap-4 rounded-lg border bg-background p-6 shadow-lg outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95"
				>
					<DialogHeader>
						<DialogTitle className="text-sm">
							{inProgress ? t("Stop what's running?") : t("Leave without saving?")}
						</DialogTitle>
						<DialogDescription className="text-xs">
							{inProgress
								? t(
										"If you leave now, it stops. Anything already sent finishes on its own, but nothing else is done and half-finished work isn't saved.",
									)
								: t("What you've typed in this window will be lost.")}
						</DialogDescription>
					</DialogHeader>
					<DialogFooter>
						<Button type="button" variant="outline" size="sm" onClick={onStay}>
							{inProgress ? t("Keep waiting") : t("Keep editing")}
						</Button>
						<Button type="button" variant="destructive" size="sm" onClick={onLeave}>
							{inProgress ? t("Stop and leave") : t("Leave without saving")}
						</Button>
					</DialogFooter>
				</DialogPrimitive.Content>
			</DialogPortal>
		</DialogPrimitive.Root>
	);
}

function DialogOverlay({
	className,
	...props
}: React.ComponentProps<typeof DialogPrimitive.Overlay>) {
	return (
		<DialogPrimitive.Overlay
			data-slot="dialog-overlay"
			className={cn(
				// Overlay with a SOFT blur behind (Claudio, 2026-08-31): what is underneath stays
				// recognisable, but stops competing with the dialog.
				//
				// 🛑 It goes here, in the shared overlay, and not in a single dialog: the login blurring and
				// the rename one not is the kind of inconsistency nobody can explain but everybody notices.
				//
				// 3px, no more. Above ~6px the background turns into a smudge, and then the black veil is
				// superfluous; and since `backdrop-filter` is painted by the GPU on every frame of the
				// window, raising it is paid for in a desktop app that may have a table of a thousand rows
				// behind. That is also why the black drops from 50 % to 40 %: with blur, the previous veil
				// darkened too much.
				"fixed inset-0 z-50 bg-black/40 backdrop-blur-[3px] data-[state=closed]:animate-out data-[state=closed]:fill-mode-forwards data-[state=closed]:fade-out-0 data-[state=open]:animate-in data-[state=open]:fade-in-0",
				className,
			)}
			{...props}
		/>
	);
}

function DialogContent({
	className,
	children,
	showCloseButton = true,
	ref,
	ocupado: busy = false,
	alInterrumpir: onInterrupt,
	cambiosSinGuardar: unsavedChanges,
	onEscapeKeyDown,
	onPointerDownOutside,
	onFocusOutside,
	...props
}: React.ComponentProps<typeof DialogPrimitive.Content> & {
	showCloseButton?: boolean;
	/** There is a job in progress that does NOT go through the form's action (a search, a
	 *  wait). With it, leaving asks first. */
	ocupado?: boolean;
	/** How that job is stopped if the person says yes. */
	alInterrumpir?: () => void;
	/** Whether there is something unsaved. If not stated, the dialog works it out: what is
	 *  typed into its fields and the boxes that are checked count as typed, except inside
	 *  something with `data-filtro` (a search box). A dialog that stays open after saving says
	 *  so with `false`. */
	cambiosSinGuardar?: boolean;
}) {
	// 🛑 A viewer inside (PDF) keeps the focus, and with it, `Esc`. See `useFrameFocus`: it
	// applies to ALL dialogs, not just the viewer's.
	// The node goes in state, not in a ref: the Radix portal mounts the content an instant
	// AFTER this component.
	const [node, setNode] = React.useState<HTMLDivElement | null>(null);
	useFrameFocus(node);

	// What decides whether leaving asks. In refs, because they are read by handlers that Radix
	// keeps.
	const processes = React.useRef(new Set<() => void>());
	/** Where something has been typed: the field's form (or the field, if it is not in one).
	 *  It counts while it is still on screen: a form that goes away —the creation of an account
	 *  that has already been saved and goes back to the list— takes its own with it. */
	const touchedElements = React.useRef(new Set<Element>());
	const [exitPrompt, setExitPrompt] = React.useState<{
		salir: () => void;
		enCurso: boolean;
	} | null>(null);
	const state = React.useRef({ ocupado: busy, cambiosSinGuardar: unsavedChanges });
	state.current = { ocupado: busy, cambiosSinGuardar: unsavedChanges };
	const hasUnsavedNow = () =>
		state.current.cambiosSinGuardar ?? [...touchedElements.current].some((el) => el.isConnected);
	const isInProgress = () => state.current.ocupado || processes.current.size > 0;
	const closeRef = React.useRef<HTMLButtonElement>(null);

	// What has been typed: what is typed into the fields of THIS dialog (not of a nested one)
	// and the boxes that are clicked. Only what the person does (`isTrusted`): a value set by
	// code is not “something typed”. And what searches or moves instead of saving does not
	// count: what is inside `data-filtro` (`CampoBuscar` already has it) and the sliders.
	React.useEffect(() => {
		if (!node) return;
		const isOwn = (t: EventTarget | null) => {
			const el = t instanceof Element ? t : null;
			return (
				!!el &&
				el.closest('[data-slot="dialog-content"]') === node &&
				!el.closest('[data-filtro], [role="slider"], input[type="range"], input[type="search"]')
			);
		};
		const record = (el: Element) => touchedElements.current.add(el.closest("form") ?? el);
		const onType = (e: Event) => {
			if (e.isTrusted && e.target instanceof Element && isOwn(e.target)) record(e.target);
		};
		const onPress = (e: Event) => {
			if (!e.isTrusted || !(e.target instanceof Element)) return;
			const checkbox = e.target.closest('[role="checkbox"], [role="switch"], [role="radio"]');
			if (checkbox && isOwn(checkbox)) record(checkbox);
		};
		node.addEventListener("input", onType, true);
		node.addEventListener("click", onPress, true);
		return () => {
			node.removeEventListener("input", onType, true);
			node.removeEventListener("click", onPress, true);
		};
	}, [node]);

	const dialogExit = React.useMemo<DialogExit>(
		() => ({
			empezarProceso: (interrupt) => {
				processes.current.add(interrupt);
				return () => processes.current.delete(interrupt);
			},
			hayQuePreguntar: () => isInProgress() || hasUnsavedNow(),
			pedirSalida: (leave) => {
				const inProgress = isInProgress();
				if (inProgress || hasUnsavedNow()) setExitPrompt({ salir: leave, enCurso: inProgress });
				else leave();
			},
			cerrar: () => closeRef.current?.click(),
		}),
		[],
	);
	const interruptRef = React.useRef(onInterrupt);
	interruptRef.current = onInterrupt;
	const nodeRef = React.useCallback(
		(n: HTMLDivElement | null) => {
			setNode(n);
			if (typeof ref === "function") ref(n);
			else if (ref) (ref as React.RefObject<HTMLDivElement | null>).current = n;
		},
		[ref],
	);
	return (
		<DialogPortal data-slot="dialog-portal">
			<DialogOverlay />
			<DialogPrimitive.Content
				data-slot="dialog-content"
				ref={nodeRef}
				onEscapeKeyDown={(e) => {
					onEscapeKeyDown?.(e);
					if (!e.defaultPrevented && dialogExit.hayQuePreguntar()) {
						e.preventDefault();
						dialogExit.pedirSalida(dialogExit.cerrar);
					}
				}}
				onPointerDownOutside={(e) => {
					onPointerDownOutside?.(e);
					if (!e.defaultPrevented && dialogExit.hayQuePreguntar()) {
						e.preventDefault();
						dialogExit.pedirSalida(dialogExit.cerrar);
					}
				}}
				onFocusOutside={(e) => {
					onFocusOutside?.(e);
					// Focus going away (a toast, another window) is not leaving.
					if (!e.defaultPrevented && dialogExit.hayQuePreguntar()) e.preventDefault();
				}}
				className={cn(
					// 🛑 **The default width goes WITHOUT a variant (`max-w-lg`, not `sm:max-w-lg`), and it is
					// not cosmetic.** `cn()` is `tailwind-merge`, and `tailwind-merge` does NOT deduplicate
					// across different variants: with an `sm:max-w-lg` here, the caller's `max-w-5xl` stays in
					// the list but LOSES, because Tailwind emits variant utilities AFTER the plain ones. The
					// result is the dialog stuck at 32 rem with its content overflowing at the sides —which is
					// what happened to “Correo por colocar” (2026-09-15). Without a variant, the caller's
					// `max-w-*` always wins, whether written as `max-w-5xl` or as `sm:max-w-5xl`.
					//
					// 🛑 And the screen cap becomes `w-` instead of another `max-w-`: they are different
					// properties, so the real width is `min(screen − 2rem, max-w)` and the dialog does not
					// leave the window however wide the caller asks for it.
					// 🛑 **`min-w-0` on the children, or the dialog breaks with long text** (Claudio,
					// 2026-09-17: “fix these modals that always break”).
					//
					// A child has `min-width: auto`, so a long line that cannot be broken —the subject of an
					// email from the Commission, a path, an identifier— STRETCHES the box and the content spills
					// out at the sides. And it cannot be fixed from inside: the child's `truncate` can do
					// nothing if its column has already grown for it. With `[&>*]:min-w-0` the dialog sets the
					// width and the text is cut where it has to be cut. It goes HERE, in the shared component,
					// because the bug repeated in one dialog after another.
					//
					// 🛑 **And the container is a FLEX COLUMN, not a grid** (2026-09-19). It was
					// `grid grid-cols-[minmax(0,1fr)]`, and with the height cap below that breaks in a very ugly
					// way: in a grid with its height used up, the content overflows its row and the next row is
					// already placed, so **the buttons are painted on top of the form**. In a flex column the
					// body shrinks and what does not fit scrolls.
					//
					// 🛑 **And the HEIGHT is capped, for the same reason as the width** (Claudio, 2026-09-19:
					// “let them be visible in small windows”).
					//
					// The JUDLEX window goes down to 960×640 (`minWidth`/`minHeight` in `tauri.conf.json`), and
					// an uncapped dialog grows with its content: at 640 px tall, a client form spills out at the
					// top and bottom. And it is not just that it looks bad —the dialog is CENTRED with
					// `translate-y-[-50%]`, so the excess ends up in negative coordinates, no scrollbar reaches
					// there and the Save button ceases to exist for the lawyer.
					//
					// 85vh and not `calc(100%-2rem)`: it is the cap the big dialogs already used —one formula,
					// not two— and it lets you see a bit of what is behind, which is what makes it clear that it
					// is a dialog.
					//
					// 🛑 The cap only CLIPS. For the content to remain reachable, a dialog that may grow puts its
					// body in [`DialogCuerpo`] and leaves header and buttons fixed. A short dialog —a three-line
					// confirmation— needs nothing: with the cap it can no longer overflow.
					"fixed top-[50%] left-[50%] z-50 flex flex-col w-[calc(100%-2rem)] max-w-lg max-h-[85vh] overflow-hidden translate-x-[-50%] translate-y-[-50%] gap-4 rounded-lg border bg-background p-6 shadow-lg duration-200 outline-none [&>*]:min-w-0 data-[state=closed]:animate-out data-[state=closed]:fill-mode-forwards data-[state=closed]:fade-out-0 data-[state=closed]:zoom-out-95 data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95",
					className,
				)}
				{...props}
			>
				<DialogExitContext.Provider value={dialogExit}>{children}</DialogExitContext.Provider>
				{/* The “real” exit, with no question: the code clicks it when the
				    person has already said yes. */}
				<DialogPrimitive.Close ref={closeRef} hidden tabIndex={-1} aria-hidden />
				<ConfirmExit
					abierta={exitPrompt !== null}
					enCurso={exitPrompt?.enCurso ?? false}
					onSeguir={() => setExitPrompt(null)}
					onSalir={() => {
						const p = exitPrompt;
						setExitPrompt(null);
						if (isInProgress()) {
							for (const stop of processes.current) stop();
							interruptRef.current?.();
						}
						p?.salir();
					}}
				/>
				{showCloseButton && (
					<DialogPrimitive.Close
						data-slot="dialog-close"
						onClick={(e) => {
							if (dialogExit.hayQuePreguntar()) {
								e.preventDefault();
								dialogExit.pedirSalida(dialogExit.cerrar);
							}
						}}
						className="absolute top-4 right-4 rounded-xs opacity-70 ring-offset-background transition-opacity hover:opacity-100 focus:ring-2 focus:ring-ring focus:ring-offset-2 focus:outline-hidden disabled:pointer-events-none data-[state=open]:bg-accent data-[state=open]:text-muted-foreground [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4"
					>
						<XIcon />
						<span className="sr-only">Close</span>
					</DialogPrimitive.Close>
				)}
			</DialogPrimitive.Content>
		</DialogPortal>
	);
}

/**
 * A dialog's scrollable body: what is left between the header and the buttons, and the only
 * thing that moves when it does not fit.
 *
 * 🛑 **`grid` and `overflow-hidden` on the `ScrollArea` root are not decoration: without them
 * THERE IS NO SCROLL and the buttons end up on top of the form.**
 *
 * Measured in Chromium, not deduced. The dialog is a flex column with `max-height` and **no
 * `height`**, so its children have no definite height: `flex-1` does give the `ScrollArea`
 * its height, but the Radix viewport —which is what clips— asks for `height: 100%`, and a
 * percentage against a parent with “auto” height is “auto”. Measured result: root 233 px,
 * viewport 330 px, the content running over the footer. As soon as the root is a GRID, its
 * child stretches along the block axis (which in flex-column is the main axis, and there is
 * no stretching there), the 100 % resolves and there is a scrollbar again.
 * `overflow-hidden` is also what lets the root shrink below its content. It is the sister of
 * the `ScrollArea` rule: the height cap lives on the viewport, not on the root.
 *
 * 🛑 Its `DialogContent` still has to be a flex column —it is by default; if someone gives it
 * `grid`, the content overlaps the buttons.
 *
 * ```tsx
 * <DialogContent className="flex max-w-2xl flex-col">
 *   <DialogHeader className="pr-6">…</DialogHeader>
 *   <DialogCuerpo>…</DialogCuerpo>
 *   <DialogFooter>…</DialogFooter>
 * </DialogContent>
 * ```
 *
 * 🛑 `ScrollArea` and never `overflow-y-auto`: the native scrollbar is not tinted with the
 * theme and does not damp scrolling, and in a desktop app with three skins that shows
 * (project rule, and step 8.5 of 2026-08-26).
 *
 * The `-mr-1` / `pr-1` is so that the scrollbar lands on the dialog's edge and does not eat
 * a millimetre of the text.
 */
function DialogBody({
	className,
	viewportClassName,
	children,
	...props
}: React.ComponentProps<typeof ScrollArea>) {
	return (
		<ScrollArea
			data-slot="dialog-cuerpo"
			className={cn("-mr-1 grid min-h-0 flex-1 overflow-hidden", className)}
			viewportClassName={cn("pr-1", viewportClassName)}
			{...props}
		>
			{/* A bit of breathing room at the foot (2026-10-12): without it, the edge of the last block
			    —a notice, a card— stayed stuck to the scroll cut and looked
			    cut off when reaching the bottom. */}
			<div className="pb-1.5">{children}</div>
		</ScrollArea>
	);
}

/**
 * **A dialog's form**: it wraps the body AND the footer, so that the submit button stays
 * inside the `<form>` (otherwise `useFormStatus` finds out nothing, and Enter does not
 * submit). It is a `Form`: React does not reset it.
 *
 * ```tsx
 * <DialogContent>
 *   <DialogHeader>…</DialogHeader>
 *   <DialogFormulario action={save}>
 *     <DialogCuerpo>…</DialogCuerpo>
 *     <DialogFooter>
 *       <DialogCancelar onClick={close}>Cancel</DialogCancelar>
 *       <BotonEnviar>Save</BotonEnviar>
 *     </DialogFooter>
 *   </DialogFormulario>
 * </DialogContent>
 * ```
 *
 * 🛑 **It is a flex column with `min-h-0 flex-1`, and it is not decoration.** It sits between
 * `DialogContent` and `DialogCuerpo`, and if it were a plain block the body would lose the
 * height the dialog gives it: it would stop scrolling and the buttons would leave the window
 * again (the `DialogCuerpo` rules, above). The `gap-4` and `min-w-0` repeat the dialog's own.
 */
function DialogForm({ className, ...props }: React.ComponentProps<typeof Form>) {
	return (
		<Form
			data-slot="dialog-formulario"
			className={cn("flex min-h-0 flex-1 flex-col gap-4 [&>*]:min-w-0", className)}
			{...props}
		/>
	);
}

function DialogHeader({ className, ...props }: React.ComponentProps<"div">) {
	return (
		<div
			data-slot="dialog-header"
			className={cn("flex flex-col gap-2 text-center sm:text-left", className)}
			{...props}
		/>
	);
}

function DialogFooter({
	className,
	showCloseButton = false,
	children,
	...props
}: React.ComponentProps<"div"> & {
	showCloseButton?: boolean;
}) {
	const dialogExit = React.useContext(DialogExitContext);
	return (
		<div
			data-slot="dialog-footer"
			className={cn("flex flex-col-reverse gap-2 sm:flex-row sm:justify-end", className)}
			{...props}
		>
			{children}
			{showCloseButton && (
				<DialogPrimitive.Close
					asChild
					onClick={(e) => {
						if (dialogExit?.hayQuePreguntar()) {
							e.preventDefault();
							dialogExit.pedirSalida(dialogExit.cerrar);
						}
					}}
				>
					<Button variant="outline">Close</Button>
				</DialogPrimitive.Close>
			)}
		</div>
	);
}

function DialogTitle({ className, ...props }: React.ComponentProps<typeof DialogPrimitive.Title>) {
	return (
		<DialogPrimitive.Title
			data-slot="dialog-title"
			className={cn("text-lg leading-none font-semibold", className)}
			{...props}
		/>
	);
}

function DialogDescription({
	className,
	...props
}: React.ComponentProps<typeof DialogPrimitive.Description>) {
	return (
		<DialogPrimitive.Description
			data-slot="dialog-description"
			className={cn("text-sm text-muted-foreground", className)}
			{...props}
		/>
	);
}

export {
	Dialog,
	DialogBody as DialogCuerpo,
	DialogCancel as DialogCancelar,
	DialogClose,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogForm as DialogFormulario,
	DialogHeader,
	DialogOverlay,
	DialogPortal,
	DialogTitle,
	DialogTrigger,
};
