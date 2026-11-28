import type { ImageRef } from "@/bindings/ImageRef";
import type { TableView } from "@/bindings/TableView";
import { type TableWidth, tableUrl } from "@/lib/image-url";
import { useUi } from "@/stores/ui-store";
import { visibleFace } from "./card-image";

/** The longest the images are waited for before showing the table, in ms. */
export const PRELOAD_WAIT_MS = 1500;
/** The width of the hand and zones, and that of the miniatures. */
const FIXED_WIDTHS: TableWidth[] = [244, 146];

/**
 * The URLs of what is visible right on opening the table: the faces of the
 * visible cards (battlefield, hand, the top of each zone), the backs and the
 * playmats, at the widths the board requests. Pure, for testing.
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
 * Loads and decodes the first view's images before showing the table (so they do
 * not appear card by card), for at most `PRELOAD_WAIT_MS`: what does not arrive
 * in time keeps loading and comes in later.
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
