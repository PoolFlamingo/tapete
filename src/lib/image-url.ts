import { convertFileSrc } from "@tauri-apps/api/core";
import type { CardEdits } from "@/bindings/CardEdits";
import type { PreviewParams } from "@/bindings/PreviewParams";
import type { PrintSettings } from "@/bindings/PrintSettings";

/**
 * The URLs of Rust's image protocol (`tapimg://`, `src-tauri/src/protocol.rs`).
 * `convertFileSrc("", scheme)` gives the right base on each platform (`tapimg://localhost/` on
 * Linux and macOS, `http://tapimg.localhost/` on Windows), the same trick as judlex's
 * `media-url.ts`.
 */
const SCHEME = "tapimg";

let base: string | null = null;
function protocolRoot(): string {
	if (base === null) {
		try {
			base = convertFileSrc("", SCHEME);
		} catch {
			base = `${SCHEME}://localhost/`;
		}
		if (!base.endsWith("/")) base += "/";
	}
	return base;
}

/** The protocol root (for the installed themes' `@font-face`). */
export function protocolRootUrl(): string {
	return protocolRoot();
}

/** Unpadded base64url of an ASCII string (the parameters' JSON). */
function b64url(text: string): string {
	const bytes = new TextEncoder().encode(text);
	let bin = "";
	for (const b of bytes) bin += String.fromCharCode(b);
	return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** Widths the protocol accepts (of the trim, without bleed). */
export const WIDTHS = [146, 244, 488, 672, 745, 1000] as const;
export type ThumbnailWidth = (typeof WIDTHS)[number];

export const NEUTRAL_EDITS: CardEdits = {
	rotation: "r0",
	crop: { zoom: 1, offsetX: 0, offsetY: 0 },
	adjust: {
		brightness: 0,
		exposure: 0,
		contrast: 0,
		saturation: 0,
		warmth: 0,
		vibrance: 0,
		sharpness: 0,
		clarity: 0,
		noiseReduction: 0,
		vignette: 0,
		fade: 0,
	},
};

/** A thumbnail's parameters from the deck settings. */
export function encodeParams(
	settings: PrintSettings,
	edits: CardEdits | null,
	back: boolean,
	bleedMm: number,
): PreviewParams {
	return {
		edits: edits ?? NEUTRAL_EDITS,
		edge: settings.edgeDarkening,
		back: back,
		bleedMm: bleedMm,
		bleedMode: settings.bleedMode,
		fillCorners: settings.fillCorners,
		card: settings.cardSize,
	};
}

/** URL of a blob's processed thumbnail. */
export function thumbnailUrl(blob: string, p: PreviewParams, width: ThumbnailWidth): string {
	return `${protocolRoot()}r/${blob}/${b64url(JSON.stringify(p))}/${width}`;
}

/** URL of a search result's thumbnail (Rust downloads it). */
export function searchUrl(fingerprint: string): string {
	return `${protocolRoot()}t/${fingerprint}`;
}

/** The preview of a design registered in Rust (`design_register`). */
export function designUrl(fingerprint: string, width: ThumbnailWidth): string {
	return `${protocolRoot()}d/${fingerprint}/${width}`;
}

/** That design without the art (`design_overlay`). */
export function layerUrl(fingerprint: string, width: ThumbnailWidth): string {
	return `${protocolRoot()}c/${fingerprint}/${width}`;
}

/** Sides of the reduced art the protocol accepts. */
export type ArtSide = 1000 | 2000;

/** Art from the store reduced to `side` px (the longest side). */
export function artUrl(blob: string, side: ArtSide): string {
	return `${protocolRoot()}b/${blob}/${side}`;
}

/** An extra image from a downloadable frame pack (back, finished card…). */
export function extraUrl(pack: string, index: number): string {
	return `${protocolRoot()}x/${encodeURIComponent(pack)}/${index}`;
}

/** Widths of the table images (the usual ones and the playmat's). */
export type TableWidth = ThumbnailWidth | 1920;

/**
 * An image of the game table (`src-tauri/src/table/images.rs`): that of a prepared face
 * (`propia`) or the unedited Scryfall one. The generic one (the app's back) has no URL: the
 * screen draws it.
 */
export function tableUrl(
	ref: import("@/bindings/ImageRef").ImageRef,
	width: TableWidth,
): string | null {
	switch (ref.type) {
		case "custom":
			return `${protocolRoot()}m/${ref.sha256}/${width}`;
		case "scryfall":
			return `${protocolRoot()}m/s/${ref.id}/${ref.face}/${width}`;
		default:
			return null;
	}
}
