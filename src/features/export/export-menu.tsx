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
	["moxfield", markForTranslation("For Moxfield")],
	["arena", markForTranslation("For Arena")],
	["mtgo", markForTranslation("For MTGO")],
	["texto", markForTranslation("Plain text")],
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
					label: t("Share"),
					onClick: () => void call("file_share", { path: destination }),
				}
			: {
					label: t("Show in folder"),
					onClick: () => void call("export_reveal", { path: destination }),
				};

	const copyList = async (format: ListFormat, name: string) => {
		const deck = useDeck.getState().deck;
		if (!deck) return;
		try {
			const text = await call("deck_list_text", { deck, format: format });
			if (!text.trim()) {
				toast.info(t("The deck has no cards to put in the list."));
				return;
			}
			await navigator.clipboard.writeText(text);
			toast.success(t("List copied ({formato})", { formato: t(name) }));
		} catch (e) {
			toast.error(message(e));
		}
	};

	const downloadMtgo = async () => {
		const deck = useDeck.getState().deck;
		if (!deck) return;
		try {
			const destination = await saveForExport(
				{ title: t("Download for MTGO"), filters: [{ name: "MTGO", extensions: ["txt"] }] },
				safeName(deck.name, "txt"),
			);
			if (!destination) return;
			await call("deck_list_save", { deck, format: "mtgo", path: destination });
			toast.success(t("List saved for MTGO"), { action: fileAction(destination) });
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
					title: t("Export deck with its images"),
					filters: [{ name: "Tapete", extensions: ["pbdeck"] }],
				},
				safeName(deck.name, "pbdeck"),
			);
			if (!destination) return;
			const bytes = await call("deck_export_package", { id: deck.id, path: destination });
			toast.success(t("Deck exported ({mb})", { mb: megabytes(bytes) }), {
				action: fileAction(destination),
			});
		} catch (e) {
			toast.error(message(e));
		}
	};

	return (
		<DropdownMenu>
			<WithTooltip content={t("More ways to export")}>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon"
						disabled={isDisabled}
						aria-label={t("More ways to export")}
						className="h-auto w-8 shrink-0 rounded-l-none border-l border-primary-foreground/25"
					>
						<Icon icon="lucide:ellipsis-vertical" />
					</Button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="end" className="w-60 text-xs">
				<DropdownMenuLabel className="text-[10px] text-muted-foreground uppercase">
					{t("Copy the list")}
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
					{t("Download for MTGO (.txt)")}
				</DropdownMenuItem>
				<DropdownMenuItem onSelect={() => void savePackage()}>
					<Icon icon="lucide:package" />
					{t("Deck with its images (.pbdeck)")}
				</DropdownMenuItem>
				{mobile && (
					<>
						<DropdownMenuSeparator />
						<DropdownMenuLabel className="text-[10px] text-muted-foreground uppercase">
							{t("Share")}
						</DropdownMenuLabel>
						<DropdownMenuItem onSelect={() => share(() => sharePdf(t))}>
							<Icon icon="lucide:share-2" />
							{t("Share the PDF")}
						</DropdownMenuItem>
						<DropdownMenuItem onSelect={() => share(shareList)}>
							<Icon icon="lucide:share-2" />
							{t("Share the list (text)")}
						</DropdownMenuItem>
						<DropdownMenuItem onSelect={() => share(sharePackage)}>
							<Icon icon="lucide:share-2" />
							{t("Share the deck (.pbdeck)")}
						</DropdownMenuItem>
					</>
				)}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
