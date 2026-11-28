/**
 * **Identify by photo** (desktop and gallery): drop or choose photos of real cards; Rust finds the
 * card in each one, reads it and proposes the printing. In Search, each one opens its details; from
 * “Add card”, they go into the deck with their copies. On mobile, “Scan with the camera” switches
 * to the live scanner with the same tray.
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

/** The name from a file path (an Android URI has none worth using). */
export function nameFromPath(path: string): string | undefined {
	if (path.startsWith("content://")) return undefined;
	return path.split(/[\\/]/).pop() || undefined;
}

/** Choose photos with the system dialog (the gallery on mobile) and read them. */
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

/**
 * Dropping photos onto the dialog (desktop only): reads them and says whether something is hovering
 * over it.
 */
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
				/* outside Tauri (tests) */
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

	const choose = () => choosePhotos(t("Images")).catch((e) => toast.error(message(e)));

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
				<DialogTitle>{t("Identify from a photo")}</DialogTitle>
				<DialogDescription>
					{mode.tipo === "deck"
						? t(
								"Take or choose photos of real cards: each card and its printing are recognised so you can add them to the deck.",
							)
						: t("Take or choose photos of real cards: each card and its printing are recognised.")}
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
						{t("Drop photos of cards here (one card per photo).")}
					</p>
				)}
				<div className="flex flex-wrap justify-center gap-1.5">
					{mobile && (
						<Button size="sm" onClick={() => useRecognize.getState().verVivo(true)}>
							<Icon icon="lucide:camera" />
							{t("Scan with the camera")}
						</Button>
					)}
					<Button size="sm" variant={mobile ? "outline" : "default"} onClick={() => void choose()}>
						<Icon icon="lucide:images" />
						{mobile ? t("Choose from gallery") : t("Choose images…")}
					</Button>
				</div>
			</div>
			<DialogCuerpo className="min-h-32">
				{items.length === 0 ? (
					<p className="py-10 text-center text-xs text-muted-foreground">{t("No photos yet.")}</p>
				) : (
					<Tray items={items} />
				)}
			</DialogCuerpo>
			<DialogFooter className="items-center">
				<span className="mr-auto truncate text-xs text-muted-foreground">
					{running ? t("Reading…") : items.length > 0 ? t("{n} cards recognised", { n }) : ""}
				</span>
				{items.length > 0 && (
					<Button size="sm" variant="outline" onClick={() => useRecognize.getState().vaciar()}>
						{t("Clear##empty")}
					</Button>
				)}
				{mode.tipo === "deck" && (
					<Button size="sm" onClick={() => void addCards()} disabled={n === 0 || adding}>
						{adding ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:plus" />
						)}
						{t("Add to the deck")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
