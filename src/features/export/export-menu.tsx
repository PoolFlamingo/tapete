import { toast } from "sonner";
import type { ListFormat } from "@/bindings/ListFormat";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuLabel,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { saveForExport } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { useIsMobile } from "@/lib/platform";
import { saveNow, useDeck } from "@/stores/deck-store";
import { megabytes, safeName, shareList, sharePackage, sharePdf } from "./actions";

/** Los formatos para copiar, como en «Export» de Moxfield. */
const COPY_FORMATS: [ListFormat, string][] = [
	["moxfield", markForTranslation("Para Moxfield")],
	["arena", markForTranslation("Para Arena")],
	["mtgo", markForTranslation("Para MTGO")],
	["texto", markForTranslation("En texto plano")],
];

/**
 * **Otras formas de exportar** (los tres puntos junto a «Exportar PDF»): la
 * lista del deck copiada o en un `.txt` para otras webs y clientes, y el deck
 * entero con sus imágenes (`.pbdeck`). Rust escribe la lista
 * (`proxy_core::decklist::exportar`).
 */
export function ExportMenu({ deshabilitado: isDisabled }: { deshabilitado: boolean }) {
	const { t, mensaje: message } = useLang();
	// Compartir existe solo en móvil; «Mostrar en carpeta», solo fuera de él.
	const mobile = useIsMobile();

	const share = (f: () => Promise<void>) => {
		f().catch((e) => toast.error(message(e)));
	};

	/** El botón del aviso de «guardado»: enseñar el fichero (escritorio) o compartirlo (móvil). */
	const fileAction = (destination: string) =>
		mobile
			? {
					label: t("Compartir"),
					onClick: () => void call("file_share", { path: destination }),
				}
			: {
					label: t("Mostrar en carpeta"),
					onClick: () => void call("export_reveal", { path: destination }),
				};

	const copyList = async (format: ListFormat, name: string) => {
		const deck = useDeck.getState().deck;
		if (!deck) return;
		try {
			const text = await call("deck_list_text", { deck, format: format });
			if (!text.trim()) {
				toast.info(t("El deck no tiene cartas que poner en la lista."));
				return;
			}
			await navigator.clipboard.writeText(text);
			toast.success(t("Lista copiada ({formato})", { formato: t(name) }));
		} catch (e) {
			toast.error(message(e));
		}
	};

	const downloadMtgo = async () => {
		const deck = useDeck.getState().deck;
		if (!deck) return;
		try {
			const destination = await saveForExport(
				{ title: t("Descargar para MTGO"), filters: [{ name: "MTGO", extensions: ["txt"] }] },
				safeName(deck.name, "txt"),
			);
			if (!destination) return;
			await call("deck_list_save", { deck, format: "mtgo", path: destination });
			toast.success(t("Lista guardada para MTGO"), { action: fileAction(destination) });
		} catch (e) {
			toast.error(message(e));
		}
	};

	const savePackage = async () => {
		const deck = useDeck.getState().deck;
		if (!deck) return;
		try {
			await saveNow();
			const destination = await saveForExport(
				{
					title: t("Exportar deck con sus imágenes"),
					filters: [{ name: "Tapete", extensions: ["pbdeck"] }],
				},
				safeName(deck.name, "pbdeck"),
			);
			if (!destination) return;
			const bytes = await call("deck_export_package", { id: deck.id, path: destination });
			toast.success(t("Deck exportado ({mb})", { mb: megabytes(bytes) }), {
				action: fileAction(destination),
			});
		} catch (e) {
			toast.error(message(e));
		}
	};

	return (
		<DropdownMenu>
			<WithTooltip content={t("Más formas de exportar")}>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon"
						disabled={isDisabled}
						aria-label={t("Más formas de exportar")}
						className="h-auto w-8 shrink-0 rounded-l-none border-l border-primary-foreground/25"
					>
						<Icon icon="lucide:ellipsis-vertical" />
					</Button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="end" className="w-60 text-xs">
				<DropdownMenuLabel className="text-[10px] text-muted-foreground uppercase">
					{t("Copiar la lista")}
				</DropdownMenuLabel>
				{COPY_FORMATS.map(([format, name]) => (
					<DropdownMenuItem key={format} onSelect={() => void copyList(format, name)}>
						<Icon icon="lucide:clipboard-copy" />
						{t(name)}
					</DropdownMenuItem>
				))}
				<DropdownMenuSeparator />
				<DropdownMenuItem onSelect={() => void downloadMtgo()}>
					<Icon icon="lucide:download" />
					{t("Descargar para MTGO (.txt)")}
				</DropdownMenuItem>
				<DropdownMenuItem onSelect={() => void savePackage()}>
					<Icon icon="lucide:package" />
					{t("Deck con sus imágenes (.pbdeck)")}
				</DropdownMenuItem>
				{mobile && (
					<>
						<DropdownMenuSeparator />
						<DropdownMenuLabel className="text-[10px] text-muted-foreground uppercase">
							{t("Compartir")}
						</DropdownMenuLabel>
						<DropdownMenuItem onSelect={() => share(() => sharePdf(t))}>
							<Icon icon="lucide:share-2" />
							{t("Compartir el PDF")}
						</DropdownMenuItem>
						<DropdownMenuItem onSelect={() => share(shareList)}>
							<Icon icon="lucide:share-2" />
							{t("Compartir la lista (texto)")}
						</DropdownMenuItem>
						<DropdownMenuItem onSelect={() => share(sharePackage)}>
							<Icon icon="lucide:share-2" />
							{t("Compartir el deck (.pbdeck)")}
						</DropdownMenuItem>
					</>
				)}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
