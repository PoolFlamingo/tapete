import type { ImageRef } from "@/bindings/ImageRef";
import type { TableView } from "@/bindings/TableView";
import { type TableWidth, tableUrl } from "@/lib/image-url";
import { useUi } from "@/stores/ui-store";
import { visibleFace } from "./card-image";

/** Lo más que se espera a las imágenes antes de enseñar la mesa, en ms. */
export const PRELOAD_WAIT_MS = 1500;
/** El ancho de la mano y las zonas, y el de las miniaturas. */
const FIXED_WIDTHS: TableWidth[] = [244, 146];

/**
 * Las URLs de lo que se ve nada más abrir la mesa: las caras de las cartas
 * a la vista (campo, mano, lo de arriba de cada zona), los reversos y los
 * tapetes, a los anchos que pide el tablero. Pura, para probarla.
 */
export function urlsToPreload(v: TableView, quality: TableWidth): string[] {
	const refs: ImageRef[] = [];
	for (const j of v.jugadores) {
		refs.push(j.dorso);
	}
	for (const c of v.cartas) refs.push(visibleFace(c));
	const urls = new Set<string>();
	for (const r of refs) {
		for (const a of [quality, ...FIXED_WIDTHS]) {
			const u = tableUrl(r, a);
			if (u) urls.add(u);
		}
	}
	for (const j of v.jugadores) {
		const u = j.tapete ? tableUrl(j.tapete, 1920) : null;
		if (u) urls.add(u);
	}
	return [...urls];
}

/**
 * Carga y decodifica las imágenes de la primera vista antes de enseñar la
 * mesa (así no aparecen carta a carta), como mucho `ESPERA_PRECARGA_MS`: lo
 * que no llegue a tiempo sigue cargando y entra luego.
 */
export function preload(v: TableView): Promise<void> {
	const urls = urlsToPreload(v, useUi.getState().mesa.calidad);
	if (urls.length === 0) return Promise.resolve();
	const all = Promise.allSettled(
		urls.map((u) => {
			const img = new Image();
			img.decoding = "async";
			img.src = u;
			return img.decode();
		}),
	).then(() => undefined);
	const cap = new Promise<void>((r) => window.setTimeout(r, PRELOAD_WAIT_MS));
	return Promise.race([all, cap]);
}
