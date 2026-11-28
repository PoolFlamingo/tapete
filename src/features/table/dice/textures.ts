import { type DiceStyle, styleKey } from "./appearance";
import { between, generator } from "./random";

/**
 * **El fondo de las caras**: el color con su acabado (nacarado, mármol,
 * purpurina) o la imagen propia, pintado una vez en un lienzo cuadrado. El
 * 3D lo usa de textura (un trozo distinto en cada cara) y el CSS 3D y el 2D
 * como imagen de fondo. Los acabados son dibujo con azar de semilla fija:
 * el mismo color da siempre el mismo dado.
 */

export const BACKGROUND_SIZE = 256;

const images = new Map<string, Promise<HTMLImageElement>>();
function loadImage(url: string): Promise<HTMLImageElement> {
	let p = images.get(url);
	if (!p) {
		p = new Promise((ready, reject) => {
			const img = new Image();
			img.onload = () => ready(img);
			img.onerror = reject;
			img.src = url;
		});
		images.set(url, p);
	}
	return p;
}

function seedFrom(text: string): number {
	let h = 0x811c9dc5;
	for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193);
	return h >>> 0;
}

function pearl(ctx: CanvasRenderingContext2D, side: number, r: () => number) {
	// Un velo de colores de nácar (rosa, celeste, crema, lila) sobre el color,
	// a poca opacidad para que se note igual sobre claro que sobre oscuro.
	const g = ctx.createLinearGradient(0, 0, side, side);
	g.addColorStop(0, "rgba(255,150,215,.32)");
	g.addColorStop(0.35, "rgba(130,215,255,.3)");
	g.addColorStop(0.65, "rgba(255,240,170,.3)");
	g.addColorStop(1, "rgba(190,150,255,.32)");
	ctx.fillStyle = g;
	ctx.fillRect(0, 0, side, side);
	// Ondas suaves, como el nácar: una clara y otra tenue y oscura al lado.
	for (let k = 0; k < 7; k++) {
		const y0 = between(r, 0, side);
		const amp = between(r, side * 0.04, side * 0.12);
		const phase = between(r, 0, Math.PI * 2);
		const width = between(r, side * 0.03, side * 0.07);
		for (const [dy, oscillator] of [
			[0, `rgba(255,255,255,${between(r, 0.2, 0.35)})`],
			[width, "rgba(80,40,120,.1)"],
		] as const) {
			ctx.beginPath();
			for (let x = 0; x <= side; x += 4) {
				const y = y0 + dy + Math.sin((x / side) * Math.PI * 2 + phase) * amp;
				if (x === 0) ctx.moveTo(x, y);
				else ctx.lineTo(x, y);
			}
			ctx.strokeStyle = oscillator;
			ctx.lineWidth = width;
			ctx.stroke();
		}
	}
	const b = ctx.createRadialGradient(
		side * 0.3,
		side * 0.25,
		0,
		side * 0.3,
		side * 0.25,
		side * 0.7,
	);
	b.addColorStop(0, "rgba(255,255,255,.3)");
	b.addColorStop(1, "rgba(255,255,255,0)");
	ctx.fillStyle = b;
	ctx.fillRect(0, 0, side, side);
}

function marble(ctx: CanvasRenderingContext2D, side: number, r: () => number, light: boolean) {
	// Nubes de fondo.
	for (let k = 0; k < 14; k++) {
		const x = between(r, 0, side);
		const y = between(r, 0, side);
		const rad = between(r, side * 0.15, side * 0.45);
		const g = ctx.createRadialGradient(x, y, 0, x, y, rad);
		const oscillator = r() < 0.5 ? "255,255,255" : "0,0,0";
		g.addColorStop(0, `rgba(${oscillator},${between(r, 0.05, 0.12)})`);
		g.addColorStop(1, `rgba(${oscillator},0)`);
		ctx.fillStyle = g;
		ctx.fillRect(0, 0, side, side);
	}
	// Vetas: un camino que serpentea, en tres pasadas (ancha y tenue a fina y
	// marcada) para que parezca difuminado sin `filter` (WebKitGTK no lo tiene).
	const vein = light ? "40,30,30" : "255,255,255";
	for (let k = 0; k < 6; k++) {
		const points: [number, number][] = [];
		let x = -10;
		let y = between(r, 0, side);
		const slope = between(r, -0.6, 0.6);
		while (x < side + 10) {
			points.push([x, y]);
			x += side / 20;
			y += slope * (side / 20) + between(r, -1, 1) * (side / 16);
		}
		for (const [width, alpha] of [
			[side * 0.05, 0.06],
			[side * 0.022, 0.14],
			[side * 0.007, 0.45],
		] as const) {
			ctx.beginPath();
			points.forEach(([px, py], i) => {
				if (i === 0) ctx.moveTo(px, py);
				else ctx.lineTo(px, py);
			});
			ctx.strokeStyle = `rgba(${vein},${alpha * (k < 2 ? 1 : 0.6)})`;
			ctx.lineWidth = width * (k < 2 ? 1 : 0.6);
			ctx.lineJoin = "round";
			ctx.lineCap = "round";
			ctx.stroke();
		}
	}
}

function glitter(ctx: CanvasRenderingContext2D, side: number, r: () => number) {
	const n = Math.round((side * side) / 36);
	for (let k = 0; k < n; k++) {
		const x = between(r, 0, side);
		const y = between(r, 0, side);
		const t = between(r, 0.5, 1.6);
		const shine = r();
		ctx.fillStyle =
			shine < 0.75
				? `rgba(255,255,255,${between(r, 0.12, 0.6)})`
				: `hsla(${Math.floor(between(r, 0, 360))},90%,75%,${between(r, 0.3, 0.7)})`;
		ctx.fillRect(x, y, t, t);
	}
	// Destellos.
	for (let k = 0; k < 14; k++) {
		const x = between(r, 0, side);
		const y = between(r, 0, side);
		const t = between(r, side * 0.015, side * 0.035);
		const g = ctx.createRadialGradient(x, y, 0, x, y, t * 2.2);
		g.addColorStop(0, "rgba(255,255,255,.9)");
		g.addColorStop(1, "rgba(255,255,255,0)");
		ctx.fillStyle = g;
		ctx.fillRect(x - t * 2.2, y - t * 2.2, t * 4.4, t * 4.4);
		ctx.fillStyle = "rgba(255,255,255,.85)";
		ctx.fillRect(x - t * 2, y - 0.5, t * 4, 1);
		ctx.fillRect(x - 0.5, y - t * 2, 1, t * 4);
	}
}

const canvases = new Map<string, Promise<HTMLCanvasElement>>();

/** El fondo de las caras de un estilo (se guarda: el mismo estilo no se repinta). */
export function backgroundCanvas(e: DiceStyle): Promise<HTMLCanvasElement> {
	const key = styleKey(e);
	let p = canvases.get(key);
	if (!p) {
		p = paintBackground(e);
		canvases.set(key, p);
		// Sin crecer sin fin si se prueban muchos colores.
		if (canvases.size > 24) {
			const first = canvases.keys().next().value;
			if (first !== undefined) canvases.delete(first);
		}
	}
	return p;
}

async function paintBackground(e: DiceStyle): Promise<HTMLCanvasElement> {
	const side = BACKGROUND_SIZE;
	const c = document.createElement("canvas");
	c.width = c.height = side;
	const ctx = c.getContext("2d");
	if (!ctx) return c;
	ctx.fillStyle = e.color;
	ctx.fillRect(0, 0, side, side);
	if (e.imagen) {
		try {
			// Como `object-fit: cover`: centrada y recortada, nunca estirada (una foto
			// apaisada salía aplastada en cada cara).
			const img = await loadImage(e.imagen);
			const s = Math.min(img.naturalWidth, img.naturalHeight);
			if (s > 0) {
				const sx = (img.naturalWidth - s) / 2;
				const sy = (img.naturalHeight - s) / 2;
				ctx.drawImage(img, sx, sy, s, s, 0, 0, side, side);
				return c;
			}
		} catch {
			// Sin la imagen, el color.
		}
	}
	const r = generator(seedFrom(`${e.color}|${e.acabado}`));
	ctx.save();
	if (e.acabado === "nacarado") pearl(ctx, side, r);
	else if (e.acabado === "marmol") {
		const n = Number.parseInt(e.color.slice(1, 7), 16);
		const luminance = 0.2126 * ((n >> 16) & 255) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255);
		marble(ctx, side, r, luminance > 170);
	} else if (e.acabado === "purpurina") glitter(ctx, side, r);
	ctx.restore();
	return c;
}

const urls = new Map<HTMLCanvasElement, string>();

/** El fondo como `data:` URL, para el CSS 3D y el 2D. */
export function backgroundUrl(c: HTMLCanvasElement): string {
	let u = urls.get(c);
	if (!u) {
		u = c.toDataURL("image/jpeg", 0.9);
		urls.set(c, u);
	}
	return u;
}

/**
 * El trozo del fondo de la cara `i` (x, y y lado, en px del fondo): con un
 * acabado, un trozo distinto en cada cara para que no se repitan; con la
 * imagen propia, entera.
 */
export function faceSlice(e: DiceStyle, i: number): [number, number, number] {
	if (e.imagen || e.acabado === "liso" || e.acabado === "translucido")
		return [0, 0, BACKGROUND_SIZE];
	const r = generator(0x51ed ^ (i * 2654435761));
	const side = BACKGROUND_SIZE / 2;
	return [Math.floor(r() * side), Math.floor(r() * side), side];
}
