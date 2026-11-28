import { useEffect, useId, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import { type DiceStyle, METALS } from "./appearance";
import { faceText } from "./geometry";
import type { DiceRoll, RollPiece } from "./queue";
import { between, generator } from "./random";
import { coinHit, dieHit, shakeDice, tossCoin } from "./sounds";
import { CHAOS, HEADS, PLANESWALK, TAILS } from "./symbols";

/**
 * **The 2D dice**, the simplest: each die's silhouette spinning for a moment
 * while the numbers change, and on stopping the engine's one. For machines
 * without WebGL or without smooth CSS 3D, or for whoever prefers it (Settings).
 */

const DURATION = 900;

/** The silhouette of each die (in a 100 × 100 box). */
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
	style,
	background,
	value,
	small = false,
}: {
	p: RollPiece;
	style: DiceStyle;
	background: string;
	value: React.ReactNode;
	/** Smaller: the one in the result banner. */
	small?: boolean;
}) {
	const id = useId();
	if (p.shape === "coin") {
		const metal = METALS[style.coin];
		return (
			<div
				className={cn(
					"flex items-center justify-center rounded-full shadow-lg",
					small ? "size-11 [&_svg]:size-6" : "size-14",
				)}
				style={{
					background: `radial-gradient(circle at 40% 35%, ${metal.light}, ${metal.dark})`,
					boxShadow: `inset 0 0 0 3px ${metal.border}`,
				}}
			>
				{value}
			</div>
		);
	}
	const sides = p.shape === "planar" ? 6 : p.kind;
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
					fillOpacity={style.finish === "translucent" && !style.image ? 0.82 : 1}
					stroke="rgba(0,0,0,.35)"
					strokeWidth={3}
				/>
			</svg>
			<div
				className={cn(
					"absolute inset-0 flex items-center justify-center pt-1 font-bold",
					small ? "text-base [&_svg]:size-6" : "text-lg",
				)}
				style={{ color: style.numbers, textShadow: `0 0 3px ${style.outline}` }}
			>
				{value}
			</div>
		</div>
	);
}

function FlatSymbol({ d, fill, stroke }: { d: string; fill: string; stroke: string }) {
	return (
		<svg viewBox="0 0 100 100" className="size-8" aria-hidden>
			<path d={d} fill={fill} stroke={stroke} strokeWidth={5} paintOrder="stroke" />
		</svg>
	);
}

/** What a piece shows (at the end, the result; while spinning, another at random). */
function face(p: RollPiece, r: () => number, final: boolean, e: DiceStyle): React.ReactNode {
	if (p.shape === "coin") {
		const metal = METALS[e.coin];
		return (
			<FlatSymbol
				d={(final ? p.face : r() < 0.5) ? HEADS : TAILS}
				fill={metal.symbol}
				stroke={metal.stroke}
			/>
		);
	}
	if (p.shape === "planar") {
		const c = final ? p.face : (["planeswalk", "chaos", "blank"] as const)[Math.floor(r() * 3)];
		return c === "planeswalk" ? (
			<FlatSymbol d={PLANESWALK} fill={e.numbers} stroke={e.outline} />
		) : c === "chaos" ? (
			<FlatSymbol d={CHAOS} fill={e.numbers} stroke={e.outline} />
		) : null;
	}
	const v = final
		? p.value
		: Math.floor(r() * (p.kind === 10 ? 10 : p.kind)) + (p.kind === 10 ? 0 : 1);
	return faceText(p.kind, v, p.tens);
}

/**
 * A still piece with its result: the same one rolled on the table (in 2D), for
 * the result banner and the dice dialog.
 */
export function StillPiece({
	p,
	style,
	background,
}: {
	p: RollPiece;
	style: DiceStyle;
	background: string;
}) {
	return (
		<FlatPiece
			p={p}
			style={style}
			background={background}
			value={face(p, Math.random, true, style)}
			small
		/>
	);
}

export function FlatDice({
	roll,
	style,
	background,
	onEnd: onDone,
}: {
	roll: DiceRoll;
	style: DiceStyle;
	/** The faces' background (`data:` URL from `textures.backgroundUrl`). */
	background: string;
	onEnd: () => void;
}) {
	const stage = useRef<HTMLDivElement>(null);
	const finish = useRef(onDone);
	finish.current = onDone;
	const [stopped, setStopped] = useState(false);
	const [, setStep] = useState(0);
	const r = useRef(generator(roll.seed));

	useEffect(() => {
		const root = stage.current;
		if (!root) return;
		const rr = generator(roll.seed ^ 0x9e3779b9);
		const animations = [...root.querySelectorAll<HTMLElement>("[data-die-piece]")].map((el, i) =>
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
		// While spinning, the numbers change and rattle in the hand; on stopping, each one falls.
		const id = window.setInterval(() => setStep((n) => n + 1), 70);
		const coins = roll.pieces.every((p) => p.shape === "coin");
		if (coins) tossCoin();
		else shakeDice(roll.pieces.length, (DURATION * 0.6) / 1000);
		animations.forEach((a, i) => {
			a.onfinish = () => (roll.pieces[i]?.shape === "coin" ? coinHit(0.6) : dieHit(0.55));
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
	}, [roll.seed, roll.pieces]);

	return (
		<div ref={stage} className="absolute inset-0 flex items-center justify-center">
			<div className="flex max-w-[70%] flex-wrap items-center justify-center gap-3">
				{roll.pieces.map((p, i) => (
					<div key={i} data-die-piece={i}>
						<FlatPiece
							p={p}
							style={style}
							background={background}
							value={face(p, r.current, stopped, style)}
						/>
					</div>
				))}
			</div>
		</div>
	);
}
