import { createContext, type ReactNode, useContext, useState } from "react";
import { Icon } from "@/components/icon";
import { Sheet } from "@/components/sheet";
import { Button } from "@/components/ui/button";
import { Dialog, DialogCuerpo, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { cn } from "@/lib/utils";

/**
 * **El patrón de las hojas del móvil**, igual en toda la app: sube desde
 * abajo, con una cabecera de 3 rem (el título a la izquierda y la X a la
 * derecha, siempre en el mismo sitio) y debajo un cuerpo que se desplaza con
 * el dedo. Un menú es una hoja con filas (`FilaMenu`); un panel de opciones,
 * una hoja con lo que lleve dentro.
 *
 * Lo pinta `Hoja` (que no se toca): aquí solo se fijan la cabecera, la X y
 * el cuerpo para que todas se vean iguales.
 */
export const MENU_SHEET_CLASSES = cn(
	"gap-0 p-0",
	// La X de `DialogContent`, centrada en la cabecera y del tamaño de un botón.
	"[&>[data-slot=dialog-close]]:top-1 [&>[data-slot=dialog-close]]:right-1 [&>[data-slot=dialog-close]]:flex [&>[data-slot=dialog-close]]:size-10 [&>[data-slot=dialog-close]]:items-center [&>[data-slot=dialog-close]]:justify-center [&>[data-slot=dialog-close]]:rounded-lg [&>[data-slot=dialog-close]]:opacity-100",
);

/** Cierra la hoja de un `BotonMenu` (lo usa `FilaMenu` al pulsar). */
const CloseSheetContext = createContext<(() => void) | null>(null);

export function MenuSheet({
	abierta: isOpen,
	onCerrar: onClose,
	titulo: title,
	children,
	pie: footer,
	className,
	cuerpoClassName: bodyClassName,
	sinRelleno: noPadding = false,
}: {
	abierta: boolean;
	onCerrar: () => void;
	titulo: ReactNode;
	children: ReactNode;
	/** Lo que va fijo abajo (botones), fuera del scroll. */
	pie?: ReactNode;
	className?: string;
	cuerpoClassName?: string;
	/** Sin el relleno de 1 rem del cuerpo (una lista que pone el suyo). */
	sinRelleno?: boolean;
}) {
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<Sheet
				cambiosSinGuardar={false}
				aria-describedby={undefined}
				// Sin foco al abrir: el primer botón enseñaría su tooltip al recibirlo.
				onOpenAutoFocus={(e) => e.preventDefault()}
				className={cn(MENU_SHEET_CLASSES, className)}
			>
				<CloseSheetContext.Provider value={onClose}>
					<SheetHeader titulo={title} />
					<DialogCuerpo className="mr-0" viewportClassName="pr-0">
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
					</DialogCuerpo>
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
 * La cabecera de una hoja: 3 rem, el título a la izquierda y sitio para la X
 * (que `CLASES_HOJA_MENU` centra a su altura). Para las hojas que no usan
 * `HojaMenu` entera (un cuerpo con su propio scroll).
 */
export function SheetHeader({
	titulo: title,
	descripcion: description,
}: {
	titulo: ReactNode;
	/** Para el lector de pantalla (no se ve). */
	descripcion?: string;
}) {
	return (
		<div className="flex h-12 shrink-0 items-center border-b pr-12 pl-4">
			<DialogTitle className="min-w-0 truncate text-sm font-semibold">{title}</DialogTitle>
			{description && <DialogDescription className="sr-only">{description}</DialogDescription>}
		</div>
	);
}

/**
 * Una fila de menú dentro de una `HojaMenu`: icono, texto y, a la derecha, lo
 * que haga falta (una cuenta, un interruptor). Al pulsarla, la hoja se cierra
 * (salvo `mantener`).
 */
export function MenuRow({
	icono: icon,
	texto: text,
	onClick,
	destructiva: destructive,
	disabled,
	activa: active,
	mantener: keepOpen = false,
	marca: mark,
	extra,
	detalle: detail,
}: {
	icono?: string;
	texto: ReactNode;
	/** Lo que en escritorio dice el tooltip, debajo del texto. */
	detalle?: ReactNode;
	onClick: () => void;
	destructiva?: boolean;
	disabled?: boolean;
	/** Elegida (un orden, un filtro): en el color de la app. */
	activa?: boolean;
	/** No cerrar la hoja al pulsar. */
	mantener?: boolean;
	/** Algo pegado al icono (el punto de la actualización). */
	marca?: ReactNode;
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
					<span className="truncate">{text}</span>
					<span className="text-xs text-muted-foreground">{detail}</span>
				</span>
			) : (
				<span className="min-w-0 flex-1 truncate">{text}</span>
			)}
			{extra}
		</button>
	);
}

/**
 * El «⋯» de una barra del móvil: un botón de icono que abre una `HojaMenu`
 * con las acciones secundarias (`FilaMenu`).
 */
export function MenuButton({
	etiqueta: label,
	titulo: title,
	children,
	icono: icon = "lucide:more-horizontal",
	className,
}: {
	/** El `aria-label` del botón (y lo que enseña al mantenerlo pulsado). */
	etiqueta: string;
	/** El título de la hoja (por defecto, `etiqueta`). */
	titulo?: ReactNode;
	children: ReactNode;
	icono?: string;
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
			<MenuSheet
				abierta={isOpen}
				onCerrar={() => setIsOpen(false)}
				titulo={title ?? label}
				sinRelleno
			>
				{children}
			</MenuSheet>
		</>
	);
}

/** Cierra la `HojaMenu` en la que se está (o nada, fuera de una). */
function useCloseSheet(): () => void {
	const close = useContext(CloseSheetContext);
	return close ?? (() => {});
}

const ROW_CLASSES =
	"flex min-h-11 w-full items-center gap-3 px-4 text-left text-sm active:bg-accent disabled:opacity-50 [&_svg]:size-5 [&_svg]:shrink-0";

/**
 * Las piezas de un menú de Radix (`Item`, `Sub`, `CheckboxItem`…) pintadas
 * como filas de `HojaMenu`, para que un mismo menú se abra en el móvil como
 * hoja. Un submenú se despliega debajo de su fila. `onSelect` recibe un
 * evento: con `preventDefault()` la hoja sigue abierta (como en Radix).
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
	children,
}: {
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
			className={ROW_CLASSES}
		>
			<span className="flex size-5 shrink-0 items-center justify-center text-primary">
				{checked === true && <Icon icon="lucide:check" />}
				{checked === "indeterminate" && <Icon icon="lucide:minus" />}
			</span>
			{children}
		</button>
	);
}
