/**
 * **Identificar por foto** (escritorio y galería): soltar o elegir fotos de
 * cartas reales; Rust encuentra la carta en cada una, la lee y propone la
 * impresión. En Buscar, cada una abre su ficha; desde «Añadir carta», entran
 * al deck con sus copias. En el móvil, «Escanear con la cámara» pasa al
 * escáner en vivo con la misma bandeja.
 */
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { IMAGE_EXTENSIONS } from "@/features/decklist/actions";
import { imagesOnly } from "@/features/preview/file-drop";
import { openForImport } from "@/lib/dialogs";
import { useIsMobile } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { useRecognize } from "@/stores/recognize-store";
import { addToDeck } from "./add-recognized";
import { isReading, total } from "./logic";
import { Tray } from "./tray";

export function RecognizeDialog() {
	const isOpen = useRecognize((s) => s.abierto);
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useRecognize.getState().cerrar()}>
			{isOpen && <Content />}
		</Dialog>
	);
}

/** El nombre de una ruta de fichero (en una URI de Android no hay uno que valga). */
export function nameFromPath(path: string): string | undefined {
	if (path.startsWith("content://")) return undefined;
	return path.split(/[\\/]/).pop() || undefined;
}

/** Elegir fotos con el diálogo del sistema (la galería en el móvil) y leerlas. */
export async function choosePhotos(filterName: string): Promise<void> {
	const paths = await openForImport({
		multiple: true,
		filters: [{ name: filterName, extensions: IMAGE_EXTENSIONS }],
	});
	if (!paths?.length) return;
	await useRecognize
		.getState()
		.leer(paths.map((path) => ({ ruta: path, nombre: nameFromPath(path) })));
}

/** Soltar fotos sobre el diálogo (solo escritorio): las lee y dice si hay algo encima. */
function useDropPhotos(mobile: boolean): boolean {
	const [isOver, setIsOver] = useState(false);
	useEffect(() => {
		if (mobile) return;
		let unlisten: (() => void) | null = null;
		let alive = true;
		getCurrentWebview()
			.onDragDropEvent((ev) => {
				const p = ev.payload;
				if (p.type === "enter" || p.type === "over") setIsOver(true);
				else if (p.type === "leave") setIsOver(false);
				else if (p.type === "drop") {
					setIsOver(false);
					const photos = imagesOnly(p.paths).map((path) => ({
						ruta: path,
						nombre: nameFromPath(path),
					}));
					if (photos.length > 0) void useRecognize.getState().leer(photos);
				}
			})
			.then((f) => {
				if (alive) unlisten = f;
				else f();
			})
			.catch(() => {
				/* fuera de Tauri (tests) */
			});
		return () => {
			alive = false;
			unlisten?.();
		};
	}, [mobile]);
	return isOver;
}

function Content() {
	const { t, mensaje: message } = useLang();
	const mobile = useIsMobile();
	const items = useRecognize((s) => s.items);
	const mode = useRecognize((s) => s.modo);
	const [adding, setAdding] = useState(false);
	const isOver = useDropPhotos(mobile);
	const n = total(items);
	const running = isReading(items);

	const choose = () => choosePhotos(t("Imágenes")).catch((e) => toast.error(message(e)));

	const addCards = async () => {
		setAdding(true);
		try {
			if ((await addToDeck(items, mode, t)) > 0) useRecognize.getState().cerrar();
		} catch (e) {
			toast.error(message(e));
		} finally {
			setAdding(false);
		}
	};

	return (
		<AdaptiveDialog
			className="flex max-h-[85vh] flex-col sm:max-w-2xl"
			ocupado={running || adding}
			cambiosSinGuardar={mode.tipo === "deck" && n > 0}
		>
			<DialogHeader>
				<DialogTitle>{t("Identificar por foto")}</DialogTitle>
				<DialogDescription>
					{mode.tipo === "deck"
						? t(
								"Haz o elige fotos de cartas reales: se reconoce cada una y su impresión para añadirlas al deck.",
							)
						: t("Haz o elige fotos de cartas reales: se reconoce cada una y su impresión.")}
				</DialogDescription>
			</DialogHeader>
			<div
				className={cn(
					"flex shrink-0 flex-col items-center gap-2 rounded-lg border-2 border-dashed p-4 text-center transition-colors",
					isOver ? "border-primary bg-primary/5" : "border-border",
				)}
			>
				<Icon icon="lucide:scan-line" className="size-6 text-muted-foreground" />
				{!mobile && (
					<p className="text-xs text-muted-foreground">
						{t("Suelta aquí fotos de cartas (una carta por foto).")}
					</p>
				)}
				<div className="flex flex-wrap justify-center gap-1.5">
					{mobile && (
						<Button size="sm" onClick={() => useRecognize.getState().verVivo(true)}>
							<Icon icon="lucide:camera" />
							{t("Escanear con la cámara")}
						</Button>
					)}
					<Button size="sm" variant={mobile ? "outline" : "default"} onClick={() => void choose()}>
						<Icon icon="lucide:images" />
						{mobile ? t("Elegir de la galería") : t("Elegir imágenes…")}
					</Button>
				</div>
			</div>
			<DialogCuerpo className="min-h-32">
				{items.length === 0 ? (
					<p className="py-10 text-center text-xs text-muted-foreground">
						{t("Aún no hay ninguna foto.")}
					</p>
				) : (
					<Tray items={items} />
				)}
			</DialogCuerpo>
			<DialogFooter className="items-center">
				<span className="mr-auto truncate text-xs text-muted-foreground">
					{running ? t("Leyendo…") : items.length > 0 ? t("{n} cartas reconocidas", { n }) : ""}
				</span>
				{items.length > 0 && (
					<Button size="sm" variant="outline" onClick={() => useRecognize.getState().vaciar()}>
						{t("Vaciar")}
					</Button>
				)}
				{mode.tipo === "deck" && (
					<Button size="sm" onClick={() => void addCards()} disabled={n === 0 || adding}>
						{adding ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:plus" />
						)}
						{t("Añadir al deck")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
