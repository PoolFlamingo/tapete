import * as THREE from "three";
import { type DiceStyle, METALS } from "./appearance";
import { cornerAngles, d4Corners, facePlane, faceText, geometry } from "./geometry";
import { COIN, HZ, type Recording, simulate, TRAY_DEPTH, TRAY_WIDTH } from "./physics";
import { dieTypeOf, paintedValues } from "./pieces";
import type { DiceRoll, RollPiece } from "./queue";
import { CHAOS, HEADS, PLANESWALK, TAILS } from "./symbols";
import { BACKGROUND_SIZE, faceSlice } from "./textures";

/**
 * **Los dados en 3D** (three.js + Rapier): una escena transparente encima
 * del tablero. Cada tirada se simula entera (`fisica.ts`), se pintan los
 * números con el resultado del motor en la cara que quedó arriba y se
 * reproduce la grabación. Este módulo se carga aparte (`import()`), solo al
 * tirar con el 3D activo. El aspecto (`Estilo`) pone el fondo de las caras,
 * el color de los números, el material y el metal de la moneda.
 */

/** Cómo se pintan los números y símbolos. */
type Ink = { relleno: string; trazo: string };

/** Lo que suena: cada golpe de la física, cuando ocurre. */
export type ImpactHandler = (coin: boolean, force: number) => void;

/** Píxeles de la textura por cara. */
const CELL = 128;

type Paintable =
	| { texto: string }
	| { simbolo: string }
	/** `angulos`: dónde está cada esquina, desde la primera (que va arriba). */
	| { esquinas: string[]; angulos?: number[] }
	| null;

/** Pinta lo de una cara en el centro de una celda (con «arriba» hacia +y de la cara). */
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
		// d4: un número junto a cada esquina, mirando hacia ella.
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

/** Lo que va en la cara `i` de una pieza. */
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

/** El material de cada acabado (el color y el dibujo van en la textura). */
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

/** La malla de un dado: cada cara con su trozo de textura (números ya cambiados). */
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
		// En abanico desde el primer vértice.
		for (let j = 1; j + 1 < vs.length; j++) {
			for (const idx of [0, j, j + 1]) {
				pos.push(...g.vertices[vs[idx]]);
				uv.push(...toUv(pl.puntos[idx]));
			}
		}
		if (ctx) {
			// En el d4 las esquinas van hacia cada vértice: se gira la celda para que
			// la primera esquina quede arriba del todo.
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

/** La moneda: un cilindro con la corona y la cruz; arriba, lo que diga el motor. */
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
	// La tapa de arriba del cilindro es el lado A: lleva el resultado si quedó arriba.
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
 * Qué encuadra la cámara: la mesa entera de la física (la capa de la
 * partida) o solo donde quedan las piezas de cada tirada (una caja pequeña:
 * la muestra de Ajustes y el diálogo de los dados), para que se vean grandes.
 */
export type Framing = "mesa" | "piezas";

/** Lo que se ve alrededor de las piezas paradas, y lo mínimo que se ve (en unidades de la física). */
const PIECES_MARGIN = 1.6;
const MIN_PIECES_EXTENT = 4.5;

type TrayArea = { cx: number; cz: number; ancho: number; fondo: number };

/** Donde quedan paradas las piezas, con margen y un mínimo (una sola no sale enorme). */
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

	/** Ajusta la cámara para que la mesa de la física llene el lienzo. */
	medir() {
		const w = this.surface.clientWidth || 1;
		const h = this.surface.clientHeight || 1;
		this.renderer.setSize(w, h, false);
		const aspect = w / h;
		const z = this.zona;
		// La cámara, inclinada como siempre, mirando al centro de la zona.
		this.camara.position.set(z.cx, 14, 8 + z.cz);
		this.camara.lookAt(z.cx, 0, 0.3 + z.cz);
		// Lo que ocupa la zona vista desde la cámara inclinada.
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

	/** Simula y reproduce una tirada; se resuelve al pararse los dados. */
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
				// Los golpes de la física hasta este cuadro, al sonido.
				while (
					soundsPlayed < recording.golpes.length &&
					recording.golpes[soundsPlayed].cuadro <= k
				) {
					const g = recording.golpes[soundsPlayed++];
					// Un sonido que falla no para la animación (si no, nunca acaba).
					try {
						onImpact?.(t.piezas[g.pieza]?.forma === "moneda", g.fuerza);
					} catch {
						/* sin sonido */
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

	/** Quita las piezas de la mesa. */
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
