import * as THREE from "three";
import { type DiceStyle, METALS } from "./appearance";
import { cornerAngles, d4Corners, facePlane, faceText, geometry } from "./geometry";
import { COIN, HZ, type Recording, simulate, TRAY_DEPTH, TRAY_WIDTH } from "./physics";
import { dieTypeOf, paintedValues } from "./pieces";
import type { DiceRoll, RollPiece } from "./queue";
import { CHAOS, HEADS, PLANESWALK, TAILS } from "./symbols";
import { BACKGROUND_SIZE, faceSlice } from "./textures";

/**
 * **The 3D dice** (three.js + Rapier): a transparent scene over the board. Each
 * roll is simulated entirely (`physics.ts`), the numbers are painted with the
 * engine's result on the face that ended up on top and the recording is played
 * back. This module is loaded separately (`import()`), only when rolling with 3D
 * active. The look (`DiceStyle`) sets the faces' background, the number color,
 * the material and the coin metal.
 */

/** How numbers and symbols are painted. */
type Ink = { relleno: string; trazo: string };

/** What makes sound: each physics hit, when it happens. */
export type ImpactHandler = (coin: boolean, force: number) => void;

/** Texture pixels per face. */
const CELL = 128;

type Paintable =
	| { texto: string }
	| { simbolo: string }
	/** `angulos`: where each corner is, from the first one (which goes at the top). */
	| { esquinas: string[]; angulos?: number[] }
	| null;

/** Paints a face's content in the center of a cell (with "up" towards the face's +y). */
function paint(
	ctx: CanvasRenderingContext2D,
	cx: number,
	cy: number,
	r: number,
	thing: Paintable,
	small: boolean,
	ink: Ink,
) {
	if (!thing) return;
	ctx.save();
	ctx.translate(cx, cy);
	ctx.fillStyle = ink.relleno;
	ctx.strokeStyle = ink.trazo;
	ctx.lineJoin = "round";
	if ("texto" in thing) {
		const t = thing.texto;
		const size = r * (small ? 0.62 : 0.85) * (t.length > 2 ? 0.75 : 1);
		ctx.font = `700 ${size}px system-ui, sans-serif`;
		ctx.textAlign = "center";
		ctx.textBaseline = "middle";
		ctx.lineWidth = size * 0.12;
		ctx.strokeText(t, 0, size * 0.04);
		ctx.fillText(t, 0, size * 0.04);
	} else if ("simbolo" in thing) {
		const k = (r * 1.2) / 100;
		ctx.scale(k, k);
		ctx.translate(-50, -50);
		const p = new Path2D(thing.simbolo);
		ctx.lineWidth = 6;
		ctx.stroke(p);
		ctx.fill(p);
	} else {
		// d4: a number next to each corner, facing it.
		thing.esquinas.forEach((t, i) => {
			const a = thing.angulos?.[i] ?? 0;
			ctx.save();
			ctx.rotate(a);
			const size = r * 0.38;
			ctx.font = `700 ${size}px system-ui, sans-serif`;
			ctx.textAlign = "center";
			ctx.textBaseline = "middle";
			ctx.lineWidth = size * 0.12;
			ctx.strokeText(t, 0, -r * 0.48);
			ctx.fillText(t, 0, -r * 0.48);
			ctx.restore();
		});
	}
	ctx.restore();
}

/** What goes on face `i` of a piece. */
function faceContent(p: RollPiece, values: number[], i: number): Paintable {
	if (p.forma === "planar") {
		return values[i] === 1 ? { simbolo: PLANESWALK } : values[i] === 6 ? { simbolo: CHAOS } : null;
	}
	if (p.forma !== "dado") return null;
	if (p.tipo === 4) {
		return { esquinas: d4Corners(geometry(4), values, i).map((v) => String(v)) };
	}
	return { texto: faceText(p.tipo, values[i], p.decenas) };
}

/** The material of each finish (the color and pattern go in the texture). */
function material(e: DiceStyle, tex: THREE.Texture): THREE.Material {
	const common = { map: tex, flatShading: true };
	switch (e.imagen ? "liso" : e.acabado) {
		case "nacarado":
			return new THREE.MeshStandardMaterial({ ...common, roughness: 0.25, metalness: 0.2 });
		case "marmol":
			return new THREE.MeshStandardMaterial({ ...common, roughness: 0.2, metalness: 0.05 });
		case "purpurina":
			return new THREE.MeshStandardMaterial({ ...common, roughness: 0.3, metalness: 0.45 });
		case "translucido":
			return new THREE.MeshStandardMaterial({
				...common,
				roughness: 0.15,
				metalness: 0,
				transparent: true,
				opacity: 0.78,
			});
		default:
			return new THREE.MeshStandardMaterial({ ...common, roughness: 0.45, metalness: 0.05 });
	}
}

/** A die's mesh: each face with its piece of texture (numbers already swapped). */
function dieMesh(
	p: RollPiece,
	face: number,
	e: DiceStyle,
	background: HTMLCanvasElement,
): THREE.Mesh {
	const ink = { relleno: e.numeros, trazo: e.contorno };
	const t = dieTypeOf(p) ?? 6;
	const g = geometry(t);
	const values = paintedValues(p, face);
	const n = g.caras.length;
	const cols = Math.ceil(Math.sqrt(n));
	const rows = Math.ceil(n / cols);
	const surface = document.createElement("canvas");
	surface.width = cols * CELL;
	surface.height = rows * CELL;
	const ctx = surface.getContext("2d");
	const pos: number[] = [];
	const uv: number[] = [];
	if (ctx) {
		ctx.fillStyle = e.color;
		ctx.fillRect(0, 0, surface.width, surface.height);
	}
	for (let i = 0; i < n; i++) {
		const col = i % cols;
		const row = Math.floor(i / cols);
		const pl = facePlane(g, i);
		const k = 0.46 / pl.radio;
		const toUv = ([x, y]: [number, number]) => [
			(col + 0.5 + x * k) / cols,
			1 - (row + 0.5 - y * k) / rows,
		];
		const vs = g.caras[i];
		// Fanned from the first vertex.
		for (let j = 1; j + 1 < vs.length; j++) {
			for (const idx of [0, j, j + 1]) {
				pos.push(...g.vertices[vs[idx]]);
				uv.push(...toUv(pl.puntos[idx]));
			}
		}
		if (ctx) {
			// On the d4 the corners point towards each vertex: the cell is rotated so that
			// the first corner ends up at the very top.
			const cx = (col + 0.5) * CELL;
			const cy = (row + 0.5) * CELL;
			const [fx, fy, fl] = faceSlice(e, i);
			ctx.drawImage(
				background,
				fx,
				fy,
				Math.min(fl, BACKGROUND_SIZE),
				Math.min(fl, BACKGROUND_SIZE),
				col * CELL,
				row * CELL,
				CELL,
				CELL,
			);
			const thing = faceContent(p, values, i);
			if (thing && "esquinas" in thing) {
				const [x0, y0] = pl.puntos[0];
				ctx.save();
				ctx.translate(cx, cy);
				ctx.rotate(Math.atan2(x0, y0));
				paint(
					ctx,
					0,
					0,
					CELL * 0.5 * (pl.radio * k * 2),
					{ ...thing, angulos: cornerAngles(pl.puntos) },
					false,
					ink,
				);
				ctx.restore();
			} else {
				paint(ctx, cx, cy, CELL * 0.5, thing, t >= 12 || t === 4 || t === 8, ink);
			}
		}
	}
	const geo = new THREE.BufferGeometry();
	geo.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
	geo.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
	geo.computeVertexNormals();
	const tex = new THREE.CanvasTexture(surface);
	tex.colorSpace = THREE.SRGBColorSpace;
	tex.anisotropy = 4;
	const m = new THREE.Mesh(geo, material(e, tex));
	m.castShadow = true;
	return m;
}

/** The coin: a cylinder with heads and tails; on top, whatever the engine says. */
function coinMesh(face: boolean, sideUp: boolean, e: DiceStyle): THREE.Mesh {
	const metal = METALS[e.moneda];
	const capFace = (symbol: string) => {
		const c = document.createElement("canvas");
		c.width = c.height = CELL;
		const ctx = c.getContext("2d");
		if (ctx) {
			const grad = ctx.createRadialGradient(CELL / 2, CELL / 2, 4, CELL / 2, CELL / 2, CELL / 2);
			grad.addColorStop(0, metal.claro);
			grad.addColorStop(1, metal.oscuro);
			ctx.fillStyle = grad;
			ctx.fillRect(0, 0, CELL, CELL);
			paint(ctx, CELL / 2, CELL / 2, CELL * 0.42, { simbolo: symbol }, false, {
				relleno: metal.simbolo,
				trazo: metal.trazo,
			});
		}
		const t = new THREE.CanvasTexture(c);
		t.colorSpace = THREE.SRGBColorSpace;
		return new THREE.MeshStandardMaterial({ map: t, roughness: 0.35, metalness: 0.6 });
	};
	// The cylinder's top cap is side A: it carries the result if it ended up on top.
	const top = sideUp === face ? HEADS : TAILS;
	const bottom = top === HEADS ? TAILS : HEADS;
	const edge = new THREE.MeshStandardMaterial({
		color: metal.canto,
		roughness: 0.4,
		metalness: 0.6,
	});
	const m = new THREE.Mesh(
		new THREE.CylinderGeometry(COIN.radio, COIN.radio, COIN.grosor * 2, 40),
		[edge, capFace(top), capFace(bottom)],
	);
	m.castShadow = true;
	return m;
}

/**
 * What the camera frames: the whole physics tray (the game's layer) or only
 * where each roll's pieces end up (a small box: the Settings sample and the dice
 * dialog), so that they look big.
 */
export type Framing = "mesa" | "piezas";

/** What is visible around the stopped pieces, and the minimum visible (in physics units). */
const PIECES_MARGIN = 1.6;
const MIN_PIECES_EXTENT = 4.5;

type TrayArea = { cx: number; cz: number; ancho: number; fondo: number };

/** Where the pieces stop, with margin and a minimum (a single one does not come out huge). */
function piecesArea(g: Recording): TrayArea {
	const k = g.cuadros - 1;
	const xs = g.piezas.map((p) => p.pos[k * 3]);
	const zs = g.piezas.map((p) => p.pos[k * 3 + 2]);
	if (xs.length === 0) return { cx: 0, cz: 0, ancho: TRAY_WIDTH, fondo: TRAY_DEPTH };
	const [x0, x1, z0, z1] = [Math.min(...xs), Math.max(...xs), Math.min(...zs), Math.max(...zs)];
	return {
		cx: (x0 + x1) / 2,
		cz: (z0 + z1) / 2,
		ancho: Math.min(TRAY_WIDTH, Math.max(MIN_PIECES_EXTENT, x1 - x0 + 2 * PIECES_MARGIN)),
		fondo: Math.min(TRAY_DEPTH, Math.max(MIN_PIECES_EXTENT, z1 - z0 + 2 * PIECES_MARGIN)),
	};
}

export class DiceScene {
	private renderer: THREE.WebGLRenderer;
	private escena = new THREE.Scene();
	private camara = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 100);
	private piezas: THREE.Mesh[] = [];
	private pedido = 0;
	private zona: TrayArea = { cx: 0, cz: 0, ancho: TRAY_WIDTH, fondo: TRAY_DEPTH };

	constructor(
		private surface: HTMLCanvasElement,
		private framing: Framing = "mesa",
	) {
		this.renderer = new THREE.WebGLRenderer({ canvas: surface, alpha: true, antialias: true });
		this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
		this.renderer.shadowMap.enabled = true;
		this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
		this.escena.add(new THREE.AmbientLight(0xffffff, 1.4));
		const sun = new THREE.DirectionalLight(0xffffff, 2.2);
		sun.position.set(4, 14, 6);
		sun.castShadow = true;
		sun.shadow.mapSize.set(1024, 1024);
		Object.assign(sun.shadow.camera, {
			left: -TRAY_WIDTH / 2,
			right: TRAY_WIDTH / 2,
			top: TRAY_DEPTH / 2,
			bottom: -TRAY_DEPTH / 2,
		});
		this.escena.add(sun);
		const floor = new THREE.Mesh(
			new THREE.PlaneGeometry(TRAY_WIDTH + 4, TRAY_DEPTH + 4),
			new THREE.ShadowMaterial({ opacity: 0.35 }),
		);
		floor.rotation.x = -Math.PI / 2;
		floor.receiveShadow = true;
		this.escena.add(floor);
		this.medir();
	}

	/** Adjusts the camera so that the physics tray fills the canvas. */
	medir() {
		const w = this.surface.clientWidth || 1;
		const h = this.surface.clientHeight || 1;
		this.renderer.setSize(w, h, false);
		const aspect = w / h;
		const z = this.zona;
		// The camera, tilted as always, looking at the center of the area.
		this.camara.position.set(z.cx, 14, 8 + z.cz);
		this.camara.lookAt(z.cx, 0, 0.3 + z.cz);
		// What the area takes up as seen from the tilted camera.
		const tilt = Math.cos(Math.atan2(8, 14));
		const halfHeight = Math.max((z.fondo * tilt) / 2 + 0.6, (z.ancho / 2 + 0.6) / aspect);
		const halfWidth = halfHeight * aspect;
		Object.assign(this.camara, {
			left: -halfWidth,
			right: halfWidth,
			top: halfHeight,
			bottom: -halfHeight,
		});
		this.camara.updateProjectionMatrix();
	}

	private limpiar() {
		for (const m of this.piezas) {
			this.escena.remove(m);
			m.geometry.dispose();
			for (const mat of Array.isArray(m.material) ? m.material : [m.material]) {
				(mat as THREE.MeshStandardMaterial).map?.dispose();
				mat.dispose();
			}
		}
		this.piezas = [];
	}

	/** Simulates and plays a roll; resolves when the dice stop. */
	async tirar(
		t: DiceRoll,
		style: DiceStyle,
		background: HTMLCanvasElement,
		onImpact?: ImpactHandler,
	): Promise<void> {
		const requested = ++this.pedido;
		const recording: Recording = await simulate(
			t.piezas.map((p) =>
				p.forma === "moneda" ? { forma: "moneda" } : { forma: "dado", tipo: dieTypeOf(p) ?? 6 },
			),
			t.semilla,
		);
		if (requested !== this.pedido) return;
		this.limpiar();
		if (this.framing === "piezas") this.zona = piecesArea(recording);
		this.piezas = t.piezas.map((p, i) => {
			const f = recording.finales[i];
			const m =
				p.forma === "moneda"
					? coinMesh(p.cara, f.ladoA, style)
					: dieMesh(p, f.cara, style, background);
			this.escena.add(m);
			return m;
		});
		this.medir();
		await new Promise<void>((ready) => {
			const initial = performance.now();
			let soundsPlayed = 0;
			const frame = () => {
				if (requested !== this.pedido) return ready();
				const k = Math.min(
					recording.cuadros - 1,
					Math.floor(((performance.now() - initial) / 1000) * HZ),
				);
				// The physics hits up to this frame, to the sound.
				while (
					soundsPlayed < recording.golpes.length &&
					recording.golpes[soundsPlayed].cuadro <= k
				) {
					const g = recording.golpes[soundsPlayed++];
					// A failing sound does not stop the animation (otherwise it never ends).
					try {
						onImpact?.(t.piezas[g.pieza]?.forma === "moneda", g.fuerza);
					} catch {
						/* without sound */
					}
				}
				recording.piezas.forEach((g, i) => {
					const m = this.piezas[i];
					m.position.set(g.pos[k * 3], g.pos[k * 3 + 1], g.pos[k * 3 + 2]);
					m.quaternion.set(g.rot[k * 4], g.rot[k * 4 + 1], g.rot[k * 4 + 2], g.rot[k * 4 + 3]);
				});
				this.renderer.render(this.escena, this.camara);
				if (k >= recording.cuadros - 1) ready();
				else requestAnimationFrame(frame);
			};
			requestAnimationFrame(frame);
		});
	}

	/** Removes the pieces from the table. */
	recoger() {
		this.pedido++;
		this.limpiar();
		this.renderer.render(this.escena, this.camara);
	}

	destruir() {
		this.recoger();
		this.renderer.dispose();
	}
}
