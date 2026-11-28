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

/** How long the result stays on screen, in ms. */
const RESULT_MS = 2200;

/**
 * The longest we wait for a roll to finish animating, in ms (the physics lasts
 * 4 s at most, plus loading three and Rapier the first time). After that the
 * result comes out anyway: an animation that never ends must not leave the queue
 * stopped and the rest of the game without dice.
 */
const ROLL_CAP_MS = 8000;

/**
 * **The dice layer**, on top of the board: it shows each roll that arrives
 * (`useDice`) at the chosen level —3D with three.js and physics, low poly CSS 3D
 * or 2D— and then the result in large. It does not catch the mouse except for
 * the result banner (a click removes it). With reduced animations only the
 * result comes out.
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
	// The 3D did not finish a roll: from the next one on, CSS 3D.
	const hung3d = useRef(false);
	const { color, mia: mine } = useRoller(roll?.actor ?? null);
	const appearance = useDiceAppearance((s) => s.vista);
	useEffect(() => {
		void useDiceAppearance.getState().cargar();
	}, []);
	// With 3D dice, three and Rapier are loaded in an idle moment when opening the
	// table: the first roll does not stand waiting for them.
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
	// The faces' background is painted once per style (with an image, when it loads).
	const [background, setBackground] = useState<{
		clave: string;
		lienzo: HTMLCanvasElement;
		url: string;
	} | null>(null);
	const key = styleKey(style);
	useEffect(() => {
		let alive = true;
		void backgroundCanvas(style).then((surface) => {
			// The same style changes nothing (otherwise, the 3D would roll again).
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

	// Without animations, straight to the result.
	useEffect(() => {
		if (roll && level === null) setStopInfo(roll.id);
	}, [roll, level]);

	// If the animation does not finish (the 3D hung or not painting), the result
	// anyway, and the following ones in CSS 3D.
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

	// On finishing (and after showing the result), the next one.
	useEffect(() => {
		if (!roll || stopInfo !== roll.id) return;
		const id = window.setTimeout(() => {
			scene.current?.recoger();
			if (hung3d.current) setFailed3d(true);
			useDice.getState().siguiente();
		}, RESULT_MS);
		return () => window.clearTimeout(id);
	}, [roll, stopInfo]);

	// The 3D one: the scene is created the first time (three and Rapier are separate).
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
				// Without WebGL or WebAssembly: CSS 3D from now on.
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
		// Between the top bar and the hand: the physics tray fits there.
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
