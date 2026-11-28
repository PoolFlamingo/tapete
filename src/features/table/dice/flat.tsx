import { useEffect, useId, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import { type DiceStyle, METALS } from "./appearance";
import { faceText } from "./geometry";
import type { DiceRoll, RollPiece } from "./queue";
import { between, generator } from "./random";
import { coinHit, dieHit, shakeDice, tossCoin } from "./sounds";
import { CHAOS, HEADS, PLANESWALK, TAILS } from "./symbols";

/**
 * **Los dados en 2D**, lo más sencillo: la silueta de cada dado girando un
 * momento mientras cambian los números, y al parar el del motor. Para equipos
 * sin WebGL ni soltura con el CSS 3D, o para quien lo prefiera (Ajustes).
 */

const DURATION = 900;

/** La silueta de cada dado (en una caja de 100 × 100). */
const SILHOUETTES: Record<number, string> = {
	4: "50,8 94,86 6,86",
	6: "12,12 88,12 88,88 12,88",
	8: "50,4 94,50 50,96 6,50",
	10: "50,4 92,42 50,96 8,42",
	12: "50,4 95,37 78,92 22,92 5,37",
	20: "50,3 92,27 92,73 50,97 8,73 8,27",
};

function FlatPiece({
	p,
	estilo: style,
	fondo: background,
	valor: value,
	pequena: small = false,
}: {
	p: RollPiece;
	estilo: DiceStyle;
	fondo: string;
	valor: React.ReactNode;
	/** Más pequeña: la del cartel del resultado. */
	pequena?: boolean;
}) {
	const id = useId();
	if (p.forma === "moneda") {
		const metal = METALS[style.moneda];
		return (
			<div
				className={cn(
					"flex items-center justify-center rounded-full shadow-lg",
					small ? "size-11 [&_svg]:size-6" : "size-14",
				)}
				style={{
					background: `radial-gradient(circle at 40% 35%, ${metal.claro}, ${metal.oscuro})`,
					boxShadow: `inset 0 0 0 3px ${metal.borde}`,
				}}
			>
				{value}
			</div>
		);
	}
	const sides = p.forma === "planar" ? 6 : p.tipo;
	return (
		<div className={cn("relative drop-shadow-lg", small ? "size-12" : "size-16")}>
			<svg viewBox="0 0 100 100" className="absolute inset-0" aria-hidden>
				<defs>
					<pattern id={id} patternUnits="userSpaceOnUse" width={100} height={100}>
						<image
							href={background}
							width={100}
							height={100}
							preserveAspectRatio="xMidYMid slice"
						/>
					</pattern>
				</defs>
				<polygon
					points={SILHOUETTES[sides] ?? SILHOUETTES[6]}
					fill={`url(#${CSS.escape(id)})`}
					fillOpacity={style.acabado === "translucido" && !style.imagen ? 0.82 : 1}
					stroke="rgba(0,0,0,.35)"
					strokeWidth={3}
				/>
			</svg>
			<div
				className={cn(
					"absolute inset-0 flex items-center justify-center pt-1 font-bold",
					small ? "text-base [&_svg]:size-6" : "text-lg",
				)}
				style={{ color: style.numeros, textShadow: `0 0 3px ${style.contorno}` }}
			>
				{value}
			</div>
		</div>
	);
}

function FlatSymbol({
	d,
	relleno: fill,
	trazo: stroke,
}: {
	d: string;
	relleno: string;
	trazo: string;
}) {
	return (
		<svg viewBox="0 0 100 100" className="size-8" aria-hidden>
			<path d={d} fill={fill} stroke={stroke} strokeWidth={5} paintOrder="stroke" />
		</svg>
	);
}

/** Lo que enseña una pieza (al final, el resultado; mientras gira, otro al azar). */
function face(p: RollPiece, r: () => number, final: boolean, e: DiceStyle): React.ReactNode {
	if (p.forma === "moneda") {
		const metal = METALS[e.moneda];
		return (
			<FlatSymbol
				d={(final ? p.cara : r() < 0.5) ? HEADS : TAILS}
				relleno={metal.simbolo}
				trazo={metal.trazo}
			/>
		);
	}
	if (p.forma === "planar") {
		const c = final ? p.cara : (["planeswalk", "caos", "nada"] as const)[Math.floor(r() * 3)];
		return c === "planeswalk" ? (
			<FlatSymbol d={PLANESWALK} relleno={e.numeros} trazo={e.contorno} />
		) : c === "caos" ? (
			<FlatSymbol d={CHAOS} relleno={e.numeros} trazo={e.contorno} />
		) : null;
	}
	const v = final
		? p.valor
		: Math.floor(r() * (p.tipo === 10 ? 10 : p.tipo)) + (p.tipo === 10 ? 0 : 1);
	return faceText(p.tipo, v, p.decenas);
}

/**
 * Una pieza quieta con su resultado: la misma que se tira en la mesa (en 2D),
 * para el cartel del resultado y el diálogo de los dados.
 */
export function StillPiece({
	p,
	estilo: style,
	fondo: background,
}: {
	p: RollPiece;
	estilo: DiceStyle;
	fondo: string;
}) {
	return (
		<FlatPiece
			p={p}
			estilo={style}
			fondo={background}
			valor={face(p, Math.random, true, style)}
			pequena
		/>
	);
}

export function FlatDice({
	tirada: roll,
	estilo: style,
	fondo: background,
	alAcabar: onDone,
}: {
	tirada: DiceRoll;
	estilo: DiceStyle;
	/** El fondo de las caras (`data:` URL de `texturas.urlFondo`). */
	fondo: string;
	alAcabar: () => void;
}) {
	const stage = useRef<HTMLDivElement>(null);
	const finish = useRef(onDone);
	finish.current = onDone;
	const [stopped, setStopped] = useState(false);
	const [, setStep] = useState(0);
	const r = useRef(generator(roll.semilla));

	useEffect(() => {
		const root = stage.current;
		if (!root) return;
		const rr = generator(roll.semilla ^ 0x9e3779b9);
		const animations = [...root.querySelectorAll<HTMLElement>("[data-pieza]")].map((el, i) =>
			el.animate(
				[
					{ transform: `translate(${between(rr, -80, 80)}px, 220px) rotate(0deg) scale(.7)` },
					{
						transform: `translate(0, -20px) rotate(${between(rr, 400, 700)}deg) scale(1.1)`,
						offset: 0.7,
					},
					{ transform: "translate(0, 0) rotate(720deg) scale(1)" },
				],
				{ duration: DURATION, delay: i * 40, easing: "cubic-bezier(.2,.7,.3,1)", fill: "forwards" },
			),
		);
		// Mientras gira, los números cambian y suenan en la mano; al parar, cada uno cae.
		const id = window.setInterval(() => setStep((n) => n + 1), 70);
		const coins = roll.piezas.every((p) => p.forma === "moneda");
		if (coins) tossCoin();
		else shakeDice(roll.piezas.length, (DURATION * 0.6) / 1000);
		animations.forEach((a, i) => {
			a.onfinish = () => (roll.piezas[i]?.forma === "moneda" ? coinHit(0.6) : dieHit(0.55));
		});
		let alive = true;
		void Promise.all(animations.map((a) => a.finished)).then(() => {
			window.clearInterval(id);
			if (!alive) return;
			setStopped(true);
			finish.current();
		});
		return () => {
			alive = false;
			window.clearInterval(id);
			for (const a of animations) a.cancel();
		};
	}, [roll.semilla, roll.piezas]);

	return (
		<div ref={stage} className="absolute inset-0 flex items-center justify-center">
			<div className="flex max-w-[70%] flex-wrap items-center justify-center gap-3">
				{roll.piezas.map((p, i) => (
					<div key={i} data-pieza={i}>
						<FlatPiece
							p={p}
							estilo={style}
							fondo={background}
							valor={face(p, r.current, stopped, style)}
						/>
					</div>
				))}
			</div>
		</div>
	);
}
