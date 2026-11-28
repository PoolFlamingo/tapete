import { useEffect, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { useNoAnimations } from "../fps";
import { type DiceStyle, styleKey } from "./appearance";
import { CssDice } from "./css3d";
import { FlatDice, StillPiece } from "./flat";
import { effectiveLevel } from "./level";
import type { DiceRoll } from "./queue";
import type { DiceScene } from "./scene3d";
import { coinHit, dieHit, tossCoin } from "./sounds";
import { backgroundCanvas, backgroundUrl } from "./textures";

/**
 * **Una tirada como en la mesa**, en una caja cualquiera: la muestra de
 * Ajustes > Mesa y el último resultado del diálogo «Dados y monedas». Usa
 * lo mismo que la capa de la partida (`capa.tsx`): con el nivel de Ajustes,
 * en 3D con three.js, la física de Rapier y sus sombras; si no hay WebGL o
 * falla, en CSS 3D; o en 2D si se pidió. La física es determinista por la
 * semilla, así que la misma tirada cae siempre igual y en la cara del motor.
 * Las piezas se quedan en la mesa al parar.
 */
export function LiveRoll({
	tirada: roll,
	estilo: style,
	sonido: sound = true,
	className,
}: {
	tirada: DiceRoll;
	estilo: DiceStyle;
	sonido?: boolean;
	className?: string;
}) {
	const requested = useUi((s) => s.mesa.dados);
	const [failed3d, setFailed3d] = useState(false);
	const noAnimations = useNoAnimations();
	const level = effectiveLevel(requested, failed3d);
	const surface = useRef<HTMLCanvasElement>(null);
	const scene = useRef<DiceScene | null>(null);
	const playSound = useRef(sound);
	playSound.current = sound;

	// El fondo de las caras, una vez por estilo.
	const key = styleKey(style);
	const [background, setBackground] = useState<{
		clave: string;
		lienzo: HTMLCanvasElement;
		url: string;
	} | null>(null);
	useEffect(() => {
		let alive = true;
		void backgroundCanvas(style).then((l) => {
			if (alive)
				setBackground((f) =>
					f?.clave === key ? f : { clave: key, lienzo: l, url: backgroundUrl(l) },
				);
		});
		return () => {
			alive = false;
		};
	}, [style, key]);
	const readyBackground = background?.clave === key ? background : null;

	// El 3D: la escena se crea la primera vez (three y Rapier van aparte).
	useEffect(() => {
		if (noAnimations || level !== "3d" || !surface.current || !readyBackground) return;
		let alive = true;
		const canvas = surface.current;
		void (async () => {
			try {
				if (!scene.current) {
					const { DiceScene } = await import("./scene3d");
					if (!alive) return;
					scene.current = new DiceScene(canvas, "piezas");
				}
				if (playSound.current && roll.piezas.some((p) => p.forma === "moneda")) tossCoin();
				await scene.current.tirar(roll, style, readyBackground.lienzo, (coin, force) => {
					if (!playSound.current) return;
					if (coin) coinHit(force);
					else dieHit(force);
				});
			} catch {
				// Sin WebGL o sin WebAssembly: CSS 3D.
				scene.current = null;
				if (alive) setFailed3d(true);
			}
		})();
		return () => {
			alive = false;
		};
	}, [noAnimations, level, roll, style, readyBackground]);

	// Al cambiar de tamaño, la cámara; al irse, la escena.
	useEffect(() => {
		const el = surface.current;
		if (!el) return;
		const obs = new ResizeObserver(() => scene.current?.medir());
		obs.observe(el);
		return () => {
			obs.disconnect();
			scene.current?.destruir();
			scene.current = null;
		};
	}, []);

	return (
		<div className={cn("relative overflow-hidden", className)}>
			<canvas
				ref={surface}
				className={cn("absolute inset-0 size-full", (noAnimations || level !== "3d") && "hidden")}
			/>
			{readyBackground && noAnimations && (
				// Con las animaciones reducidas, las piezas ya paradas.
				<div className="absolute inset-0 flex flex-wrap items-center justify-center gap-2">
					{roll.piezas.map((p, i) => (
						<StillPiece key={i} p={p} estilo={style} fondo={readyBackground.url} />
					))}
				</div>
			)}
			{readyBackground && !noAnimations && level === "css" && (
				<CssDice
					key={roll.id}
					tirada={roll}
					estilo={style}
					fondo={readyBackground.url}
					alAcabar={() => {}}
					sonido={sound}
				/>
			)}
			{readyBackground && !noAnimations && level === "2d" && (
				<FlatDice
					key={roll.id}
					tirada={roll}
					estilo={style}
					fondo={readyBackground.url}
					alAcabar={() => {}}
				/>
			)}
		</div>
	);
}
