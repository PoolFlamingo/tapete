import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect } from "react";
import { toast } from "sonner";
import { useLang } from "@/components/language-provider";
import { addCustomImages, IMAGE_EXTENSIONS, type T } from "@/features/decklist/actions";
import { isMobile } from "@/lib/platform";
import { useRecognize } from "@/stores/recognize-store";
import { replaceWithFile } from "./card-actions";

/** De lo que se arrastra, solo las imágenes que la app sabe leer. */
export function imagesOnly(filePaths: string[]): string[] {
	return filePaths.filter((p) =>
		IMAGE_EXTENSIONS.includes(p.split(".").pop()?.toLowerCase() ?? ""),
	);
}

/**
 * Suelta ficheros en `posicion` (píxeles físicos, como los da Tauri): sobre
 * una carta (`cartaEn`, en píxeles CSS) la reemplaza con la primera imagen;
 * fuera de las cartas, las añade todas como propias. `null` si no hay
 * ninguna imagen.
 */
export function dropFiles(
	filePaths: string[],
	position: { x: number; y: number },
	dpr: number,
	cardAt: (x: number, y: number) => string | undefined,
	t: T,
): Promise<void> | null {
	const images = imagesOnly(filePaths);
	if (images.length === 0) return null;
	const id = cardAt(position.x / dpr, position.y / dpr);
	return id ? replaceWithFile(id, images[0]) : addCustomImages(images, t);
}

/** El id de la carta que hay en (x, y) de la ventana, si hay alguna. */
function cardAtScreenPoint(x: number, y: number): string | undefined {
	return document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-carta]")?.dataset.carta;
}

/**
 * Arrastrar imágenes desde el gestor de ficheros: sobre una carta, la
 * reemplaza (la primera imagen); fuera de las cartas, se añaden todas como
 * cartas propias. Tauri da la posición en píxeles físicos. Solo en
 * escritorio: en móvil no se sueltan ficheros sobre la app («Añadir
 * imágenes» abre el selector del sistema). Con «Identificar por foto»
 * abierto no hace nada: las fotos que se sueltan son para ese diálogo.
 */
export function useFileDrop() {
	const { t, mensaje: message } = useLang();
	useEffect(() => {
		let unlisten: (() => void) | null = null;
		let live = true;
		void isMobile().then((mobile) => {
			if (mobile || !live) return;
			getCurrentWebview()
				.onDragDropEvent((ev) => {
					if (ev.payload.type !== "drop") return;
					// Con «Identificar por foto» abierto, las fotos son para él.
					if (useRecognize.getState().abierto) return;
					const outcome = dropFiles(
						ev.payload.paths,
						ev.payload.position,
						window.devicePixelRatio || 1,
						cardAtScreenPoint,
						t,
					);
					outcome?.catch((e) => toast.error(message(e)));
				})
				.then((f) => {
					if (live) unlisten = f;
					else f();
				})
				.catch(() => {
					/* fuera de Tauri (tests): no hay arrastre de ficheros */
				});
		});
		return () => {
			live = false;
			unlisten?.();
		};
	}, [t, message]);
}
