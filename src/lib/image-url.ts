import { convertFileSrc } from "@tauri-apps/api/core";
import type { CardEdits } from "@/bindings/CardEdits";
import type { PreviewParams } from "@/bindings/PreviewParams";
import type { PrintSettings } from "@/bindings/PrintSettings";

/**
 * Las URL del protocolo de imágenes de Rust (`pbimg://`, `src-tauri/src/protocol.rs`).
 * `convertFileSrc("", esquema)` da la base correcta en cada plataforma
 * (`pbimg://localhost/` en Linux y macOS, `http://pbimg.localhost/` en Windows),
 * el mismo truco que `media-url.ts` de judlex.
 */
const SCHEME = "pbimg";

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

/** La raíz del protocolo (para las `@font-face` de los temas instalados). */
export function protocolRootUrl(): string {
	return protocolRoot();
}

/** base64url sin relleno de un texto ASCII (el JSON de los parámetros). */
function b64url(text: string): string {
	const bytes = new TextEncoder().encode(text);
	let bin = "";
	for (const b of bytes) bin += String.fromCharCode(b);
	return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** Anchos que acepta el protocolo (el del trim, sin sangrado). */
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

/** Parámetros de una miniatura a partir de los ajustes del deck. */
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

/** URL de la miniatura procesada de un blob. */
export function thumbnailUrl(blob: string, p: PreviewParams, width: ThumbnailWidth): string {
	return `${protocolRoot()}r/${blob}/${b64url(JSON.stringify(p))}/${width}`;
}

/** URL de la miniatura de un resultado de búsqueda (la descarga Rust). */
export function searchUrl(fingerprint: string): string {
	return `${protocolRoot()}t/${fingerprint}`;
}

/** La vista previa de un diseño registrado en Rust (`design_register`). */
export function designUrl(fingerprint: string, width: ThumbnailWidth): string {
	return `${protocolRoot()}d/${fingerprint}/${width}`;
}

/** Ese diseño sin la ilustración (`design_overlay`). */
export function layerUrl(fingerprint: string, width: ThumbnailWidth): string {
	return `${protocolRoot()}c/${fingerprint}/${width}`;
}

/** Lados de la ilustración reducida que acepta el protocolo. */
export type ArtSide = 1000 | 2000;

/** Una ilustración del almacén reducida a `lado` px (el lado más largo). */
export function artUrl(blob: string, side: ArtSide): string {
	return `${protocolRoot()}b/${blob}/${side}`;
}

/** Una imagen extra de un pack de marcos descargable (reverso, carta hecha…). */
export function extraUrl(pack: string, index: number): string {
	return `${protocolRoot()}x/${encodeURIComponent(pack)}/${index}`;
}

/** Anchos de las imágenes de la mesa (los de siempre y el del tapete). */
export type TableWidth = ThumbnailWidth | 1920;

/**
 * Una imagen de la mesa de juego (`src-tauri/src/mesa/imagenes.rs`): la de
 * una cara preparada (`propia`) o la de Scryfall sin retoques. La genérica
 * (el reverso de la app) no tiene URL: la pinta la pantalla.
 */
export function tableUrl(
	ref: import("@/bindings/ImageRef").ImageRef,
	width: TableWidth,
): string | null {
	switch (ref.tipo) {
		case "propia":
			return `${protocolRoot()}m/${ref.sha256}/${width}`;
		case "scryfall":
			return `${protocolRoot()}m/s/${ref.id}/${ref.cara}/${width}`;
		default:
			return null;
	}
}
