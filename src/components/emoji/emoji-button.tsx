import { lazy, Suspense, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";

/** El selector va en su propio trozo: se baja la primera vez que se abre. */
const EmojiPicker = lazy(() => import("./emoji-picker"));

function Loading() {
	return (
		<div className="flex h-[435px] w-[352px] max-w-full items-center justify-center text-muted-foreground">
			<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
		</div>
	);
}

/**
 * **El botón de emojis de los chats** (EmojiMart): en el escritorio y la
 * tableta abre un `Popover` junto al botón; en el móvil, una `HojaMenu` que
 * sube con el selector a todo el ancho (un `Popover` de 352 px no cabe de lado
 * con el teclado, y los menús del móvil suben como hoja).
 *
 * El emoji elegido se lo da a `alElegir` (que lo mete donde está el cursor,
 * `insertarEnCursor`); el selector se queda abierto en el escritorio para
 * poner varios seguidos, y la hoja del móvil se cierra (tapa el campo).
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
				// Sin robar el foco al campo: así el cursor sigue donde estaba.
				onOpenAutoFocus={(e) => e.preventDefault()}
				onCloseAutoFocus={(e) => e.preventDefault()}
				// El chat devuelve el foco al campo tras cada emoji: eso no cierra el
				// selector (un clic fuera, sí), para poner varios seguidos.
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
