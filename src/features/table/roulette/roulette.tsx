import { useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { useLang } from "@/components/language-provider";
import { TableJobProgress } from "../job-progress";
import { sectorCenter, sectorPath, truncateName } from "./math";
import { moveWheel, type Spin, useRoulette } from "./state";

/** The wheel's radius and how far a name reaches, in drawing units. */
const RADIUS = 100;
const NAME_END = 90;
const NAME_START = 16;
const VIEW_BOX = "-110 -110 220 220";

/**
 * **The who-starts roulette**, full screen and above the dialogs (the game is
 * started from one and the table is its own stacking context). It receives no
 * clicks: with a dialog underneath, one outside would close it.
 */
export function Roulette() {
	const spin = useRoulette((s) => s.rotation);
	if (!spin) return null;
	return createPortal(<RouletteLayer rotation={spin} />, document.body);
}

function RouletteLayer({ rotation: spin }: { rotation: Spin }) {
	const { t } = useLang();
	const wheel = useRef<HTMLDivElement>(null);
	const { stop: stopInfo, stopped, sectors } = spin;

	// Launched again only when it starts braking: the end is where the braking leaves it.
	const { start, still } = spin;
	useLayoutEffect(() => {
		const g = useRoulette.getState().rotation;
		if (g && wheel.current) return moveWheel(wheel.current, g);
	}, [start, still, stopInfo]);

	const n = sectors.length;
	const letter = n > 6 ? 9 : 11;
	const maxEm = (NAME_END - NAME_START) / letter;
	const winner = stopped ? sectors.find((s) => s.id === stopInfo?.winner) : undefined;
	return (
		<div
			role="status"
			className="pointer-events-none fixed inset-0 z-[9900] flex animate-in flex-col items-center justify-center gap-4 bg-black/85 p-4 text-white duration-200 fade-in-0 landscape:[[data-form-factor=phone]_&]:flex-row landscape:[[data-form-factor=phone]_&]:gap-6"
		>
			<div
				role="img"
				aria-label={t("Who goes first?")}
				className="relative aspect-square w-[min(68vmin,26rem)] shrink-0"
			>
				{/* 🛑 What turns is a layer of its own (not a `<g>`): only that way it is painted once. */}
				<div ref={wheel} className="absolute inset-0 will-change-transform">
					<svg viewBox={VIEW_BOX} aria-hidden="true" className="size-full">
						{sectors.map((s, i) => (
							<g
								key={s.id}
								opacity={winner && winner.id !== s.id ? 0.35 : 1}
								className="transition-opacity duration-300"
							>
								<path
									d={sectorPath(i, n, RADIUS)}
									fill={s.color}
									stroke="#fff"
									strokeOpacity={0.75}
									strokeWidth={1}
								/>
								<text
									// From the center outward, along the radius of its sector.
									transform={`rotate(${sectorCenter(i, n) - 90})`}
									x={NAME_END}
									textAnchor="end"
									dominantBaseline="central"
									fontSize={letter}
									fontWeight={600}
									fill="#fff"
									stroke="rgba(0,0,0,0.65)"
									strokeWidth={2}
									paintOrder="stroke"
								>
									{truncateName(s.name, maxEm)}
								</text>
							</g>
						))}
					</svg>
				</div>
				<svg viewBox={VIEW_BOX} aria-hidden="true" className="absolute inset-0 size-full">
					<circle r={RADIUS} fill="none" stroke="#fff" strokeOpacity={0.9} strokeWidth={2.5} />
					<circle r={13} fill="#111" stroke="#fff" strokeWidth={2} />
					{/* The needle, fixed at the top. */}
					<path
						d="M0 -88 L-9 -108 H9 Z"
						fill="#fff"
						stroke="#111"
						strokeWidth={1.5}
						strokeLinejoin="round"
					/>
				</svg>
			</div>
			<div className="flex w-72 max-w-full min-w-0 flex-col items-center gap-2.5 text-center">
				<h2 className="text-lg font-semibold">{t("Who goes first?")}</h2>
				{/* With a fixed room: what is below does not make the wheel jump when it changes. */}
				<div className="flex min-h-12 w-full min-w-0 flex-col items-center justify-center gap-1">
					{winner ? (
						<p
							className="max-w-full animate-in truncate rounded-full px-4 py-1.5 text-lg font-semibold text-white shadow-lg duration-300 zoom-in-90 fade-in-0"
							style={{ background: winner.color }}
						>
							{stopInfo?.mine ? t("You go first") : t("{who} goes first", { who: winner.name })}
						</p>
					) : (
						<TableJobProgress className="w-full items-center" textClassName="text-white/70" />
					)}
				</div>
			</div>
		</div>
	);
}
