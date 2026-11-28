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
 * **A roll as on the table**, in any box: the sample in Settings > Table and the
 * last result in the "Dice and coins" dialog. It uses the same as the game's
 * layer (`layer.tsx`): with the level from Settings, in 3D with three.js,
 * Rapier physics and its shadows; if there is no WebGL or it fails, in CSS 3D;
 * or in 2D if requested. The physics is deterministic by the seed, so the same
 * roll always falls the same way and on the engine's face. The pieces stay on
 * the table when they stop.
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

	// The faces' background, once per style.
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

	// The 3D one: the scene is created the first time (three and Rapier are separate).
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
				// Without WebGL or WebAssembly: CSS 3D.
				scene.current = null;
				if (alive) setFailed3d(true);
			}
		})();
		return () => {
			alive = false;
		};
	}, [noAnimations, level, roll, style, readyBackground]);

	// On resize, the camera; on leaving, the scene.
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
				// With reduced animations, the pieces already still.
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
