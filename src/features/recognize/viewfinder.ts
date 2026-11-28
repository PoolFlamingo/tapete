/**
 * La geometría del escáner en vivo (pura, con tests): el marco guía y dónde cae
 * en la pantalla la carta que ve Rust.
 */
import type { Point } from "@/bindings/Point";

/** Proporción de una carta de Magic (63 × 88 mm). */
const ASPECT_RATIO = 63 / 88;

/** El marco guía: una carta centrada que ocupa como mucho el 75 % de la caja. */
export function guideFrame(w: number, h: number): { x: number; y: number; w: number; h: number } {
	const width = Math.min(w * 0.75, h * 0.75 * ASPECT_RATIO);
	const height = width / ASPECT_RATIO;
	return { x: (w - width) / 2, y: (h - height) / 2, w: width, h: height };
}

/**
 * Las esquinas (en fracciones del fotograma de `ancho × alto`) en píxeles de
 * la caja del visor. La vista previa llena la pantalla recortando lo que sobra
 * por los lados (`FILL_CENTER` de CameraX), así que se encaja igual; `origen`
 * es dónde empieza la caja en la pantalla.
 */
export function fitCorners(
	corners: Point[],
	width: number,
	height: number,
	screenSize: { w: number; h: number },
	origin: { left: number; top: number } = { left: 0, top: 0 },
): Point[] {
	const scale = Math.max(screenSize.w / Math.max(1, width), screenSize.h / Math.max(1, height));
	const w = width * scale;
	const h = height * scale;
	const x0 = (screenSize.w - w) / 2 - origin.left;
	const y0 = (screenSize.h - h) / 2 - origin.top;
	return corners.map((p) => ({ x: x0 + p.x * w, y: y0 + p.y * h }));
}
