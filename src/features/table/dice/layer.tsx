import { useEffect, useMemo, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { useNoAnimations } from "../fps";
import { styleFor, styleKey, useDiceAppearance, useRoller } from "./appearance";
import { CssDice } from "./css3d";
import { FlatDice } from "./flat";
import { effectiveLevel } from "./level";
import { type DiceRoll, useDice } from "./queue";
import { RandomResult } from "./result";
import type { DiceScene } from "./scene3d";
import { coinHit, dieHit, tossCoin } from "./sounds";
import { backgroundCanvas, backgroundUrl } from "./textures";

/** Lo que se queda el resultado en pantalla, en ms. */
const RESULT_MS = 2200;

/**
 * Lo más que se espera a que una tirada acabe de animarse, en ms (la física
 * dura como mucho 4 s, más la carga de three y Rapier la primera vez). Pasado
 * esto sale el resultado igual: una animación que no termina no puede dejar
 * la cola parada y sin dados el resto de la partida.
 */
const ROLL_CAP_MS = 8000;

/**
 * **La capa de los dados**, encima del tablero: enseña cada tirada que llega
 * (`useDados`) con el nivel elegido —3D con three.js y física, CSS 3D low
 * poly o 2D— y luego el resultado en grande. No capta el ratón salvo el
 * cartel del resultado (un clic lo quita). Con las animaciones reducidas
 * sale solo el resultado.
 */
export function DiceLayer() {
	const roll = useDice((s) => s.tiradas[0] ?? null);
	const requested = useUi((s) => s.mesa.dados);
	const [failed3d, setFailed3d] = useState(false);
	const noAnimations = useNoAnimations();
	const level = noAnimations ? null : effectiveLevel(requested, failed3d);
	const [stopInfo, setStopInfo] = useState<number | null>(null);
	const surface = useRef<HTMLCanvasElement>(null);
	const scene = useRef<DiceScene | null>(null);
	// El 3D no acabó una tirada: desde la siguiente, CSS 3D.
	const hung3d = useRef(false);
	const { color, mia: mine } = useRoller(roll?.actor ?? null);
	const appearance = useDiceAppearance((s) => s.vista);
	useEffect(() => {
		void useDiceAppearance.getState().cargar();
	}, []);
	// Con los dados en 3D, three y Rapier se cargan en un rato libre al abrir la
	// mesa: la primera tirada no se queda parada esperándolos.
	useEffect(() => {
		if (level !== "3d") return;
		const warmUp = () => {
			void import("./scene3d").catch(() => {});
			void import("./physics").then((m) => m.loadRapier()).catch(() => {});
		};
		const ric = (window as { requestIdleCallback?: (f: () => void) => number }).requestIdleCallback;
		const id = ric ? ric(warmUp) : window.setTimeout(warmUp, 1500);
		return () => {
			if (!ric) window.clearTimeout(id);
		};
	}, [level]);
	const style = useMemo(() => styleFor(appearance, color, mine), [appearance, color, mine]);
	// El fondo de las caras se pinta una vez por estilo (con imagen, al cargarla).
	const [background, setBackground] = useState<{
		clave: string;
		lienzo: HTMLCanvasElement;
		url: string;
	} | null>(null);
	const key = styleKey(style);
	useEffect(() => {
		let alive = true;
		void backgroundCanvas(style).then((surface) => {
			// El mismo estilo no cambia nada (si no, el 3D volvería a tirar).
			if (alive)
				setBackground((f) =>
					f?.clave === key ? f : { clave: key, lienzo: surface, url: backgroundUrl(surface) },
				);
		});
		return () => {
			alive = false;
		};
	}, [style, key]);
	const readyBackground = background?.clave === key ? background : null;

	// Sin animaciones, directamente el resultado.
	useEffect(() => {
		if (roll && level === null) setStopInfo(roll.id);
	}, [roll, level]);

	// Si la animación no acaba (el 3D colgado o sin pintar), el resultado igual,
	// y las siguientes en CSS 3D.
	useEffect(() => {
		if (!roll || stopInfo === roll.id) return;
		const id = window.setTimeout(() => {
			if (level === "3d") {
				scene.current?.recoger();
				hung3d.current = true;
			}
			setStopInfo(roll.id);
		}, ROLL_CAP_MS);
		return () => window.clearTimeout(id);
	}, [roll, stopInfo, level]);

	// Al acabar (y tras enseñar el resultado), la siguiente.
	useEffect(() => {
		if (!roll || stopInfo !== roll.id) return;
		const id = window.setTimeout(() => {
			scene.current?.recoger();
			if (hung3d.current) setFailed3d(true);
			useDice.getState().siguiente();
		}, RESULT_MS);
		return () => window.clearTimeout(id);
	}, [roll, stopInfo]);

	// El 3D: la escena se crea la primera vez (three y Rapier van aparte).
	useEffect(() => {
		if (level !== "3d" || !roll || !surface.current || !readyBackground) return;
		let alive = true;
		const canvas = surface.current;
		void (async () => {
			try {
				if (!scene.current) {
					const { DiceScene } = await import("./scene3d");
					scene.current = new DiceScene(canvas);
				}
				if (roll.piezas.some((p) => p.forma === "moneda")) tossCoin();
				await scene.current.tirar(roll, style, readyBackground.lienzo, (coin, force) =>
					coin ? coinHit(force) : dieHit(force),
				);
				if (alive) setStopInfo(roll.id);
			} catch {
				// Sin WebGL o sin WebAssembly: CSS 3D desde ahora.
				scene.current = null;
				if (alive) setFailed3d(true);
			}
		})();
		return () => {
			alive = false;
		};
	}, [level, roll, style, readyBackground]);

	useEffect(() => {
		const measure = () => scene.current?.medir();
		window.addEventListener("resize", measure);
		return () => {
			window.removeEventListener("resize", measure);
			scene.current?.destruir();
			scene.current = null;
		};
	}, []);

	const finish = (t: DiceRoll) => () => setStopInfo(t.id);
	return (
		// Entre la barra de arriba y la mano: ahí cabe la mesa de la física.
		<div className="pointer-events-none absolute inset-x-0 top-[11%] bottom-[26%] z-[7200]">
			<canvas
				ref={surface}
				className={cn("absolute inset-0 size-full", level !== "3d" && "hidden")}
			/>
			{roll && readyBackground && level === "css" && (
				<CssDice
					key={roll.id}
					tirada={roll}
					estilo={style}
					fondo={readyBackground.url}
					alAcabar={finish(roll)}
				/>
			)}
			{roll && readyBackground && level === "2d" && (
				<FlatDice
					key={roll.id}
					tirada={roll}
					estilo={style}
					fondo={readyBackground.url}
					alAcabar={finish(roll)}
				/>
			)}
			{roll && stopInfo === roll.id && (
				<button
					type="button"
					onClick={() => {
						scene.current?.recoger();
						if (hung3d.current) setFailed3d(true);
						useDice.getState().siguiente();
					}}
					className="pointer-events-auto absolute -bottom-2 left-1/2 w-72 -translate-x-1/2 animate-in rounded-xl border bg-background/95 p-1 shadow-2xl fade-in zoom-in-95"
				>
					<RandomResult cambio={roll.cambio} actor={roll.actor} />
				</button>
			)}
		</div>
	);
}
