import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect } from "react";
import { toast } from "sonner";
import { useLang } from "@/components/language-provider";
import { addCustomImages, IMAGE_EXTENSIONS, type T } from "@/features/decklist/actions";
import { isMobile } from "@/lib/platform";
import { useRecognize } from "@/stores/recognize-store";
import { replaceWithFile } from "./card-actions";

/** Of what is dragged, only the images the app can read. */
export function imagesOnly(filePaths: string[]): string[] {
	return filePaths.filter((p) =>
		IMAGE_EXTENSIONS.includes(p.split(".").pop()?.toLowerCase() ?? ""),
	);
}

/**
 * Drops files at `position` (physical pixels, as Tauri gives them): on a card (`cardAt`, in CSS
 * pixels) it replaces it with the first image; outside the cards, adds them all as custom cards.
 * `null` if there is no image.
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

/** The id of the card at (x, y) of the window, if there is one. */
function cardAtScreenPoint(x: number, y: number): string | undefined {
	return document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-carta]")?.dataset.carta;
}

/**
 * Dragging images from the file manager: on a card, it replaces it (the first image); outside the
 * cards, all of them are added as custom cards. Tauri gives the position in physical pixels. Only
 * on desktop: on mobile files are not dropped onto the app (“Add images” opens the system picker).
 * With “Identify by photo” open it does nothing: the photos dropped are for that dialog.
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
					// With “Identify by photo” open, the photos are for it.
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
					/* outside Tauri (tests): there is no file drag and drop */
				});
		});
		return () => {
			live = false;
			unlisten?.();
		};
	}, [t, message]);
}
