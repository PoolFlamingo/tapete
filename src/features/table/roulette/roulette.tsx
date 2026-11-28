import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { useLang } from "@/components/language-provider";
import { Progress } from "@/components/ui/progress";
import { useJob } from "@/stores/job-store";
import { sectorCenter, sectorPath, truncateName } from "./math";
import { angleOf, type Spin, useRoulette } from "./state";

/** El radio de la rueda y hasta dónde llega un nombre, en unidades del dibujo. */
const RADIUS = 100;
const NAME_END = 90;
const NAME_START = 16;

/**
 * **La ruleta de quién empieza**, a toda la pantalla y por encima de los diálogos
 * (la partida se empieza desde uno y la mesa es un contexto de apilado propio).
 * No recibe clics: con un diálogo debajo, uno fuera lo cerraría.
 */
export function Roulette() {
	const spin = useRoulette((s) => s.giro);
	if (!spin) return null;
	return createPortal(<RouletteLayer giro={spin} />, document.body);
}

function RouletteLayer({ giro: spin }: { giro: Spin }) {
	const { t } = useLang();
	const job = useJob((s) => (s.actual?.tipo === "mesa" ? s.actual : null));
	const wheel = useRef<SVGGElement>(null);
	const { parada: stopInfo, parado: stopped, sectores: sectors } = spin;

	// El ángulo va por su cuenta, sin pasar por React: son 60 cambios por segundo.
	// `parado` vuelve a lanzarlo para pintar una vez el ángulo final.
	useEffect(() => {
		let id = 0;
		const paint = () => {
			const g = useRoulette.getState().giro;
			if (!g || !wheel.current) return;
			wheel.current.setAttribute("transform", `rotate(${angleOf(g, performance.now())})`);
			if (!g.parado) id = requestAnimationFrame(paint);
		};
		paint();
		return () => cancelAnimationFrame(id);
	}, [stopped]);

	const n = sectors.length;
	const letter = n > 6 ? 9 : 11;
	const maxEm = (NAME_END - NAME_START) / letter;
	const winner = stopped ? sectors.find((s) => s.id === stopInfo?.ganador) : undefined;
	return (
		<div
			role="status"
			className="pointer-events-none fixed inset-0 z-[9900] flex animate-in flex-col items-center justify-center gap-4 bg-black/85 p-4 text-white backdrop-blur-sm duration-200 fade-in-0 landscape:[[data-formato=movil]_&]:flex-row landscape:[[data-formato=movil]_&]:gap-6"
		>
			<svg
				viewBox="-110 -110 220 220"
				role="img"
				aria-label={t("Who goes first?")}
				className="aspect-square w-[min(68vmin,26rem)] shrink-0 drop-shadow-2xl"
			>
				<g ref={wheel}>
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
								// Del centro hacia fuera, a lo largo del radio de su sector.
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
								{truncateName(s.nombre, maxEm)}
							</text>
						</g>
					))}
				</g>
				<circle r={RADIUS} fill="none" stroke="#fff" strokeOpacity={0.9} strokeWidth={2.5} />
				<circle r={13} fill="#111" stroke="#fff" strokeWidth={2} />
				{/* La aguja, fija arriba. */}
				<path
					d="M0 -88 L-9 -108 H9 Z"
					fill="#fff"
					stroke="#111"
					strokeWidth={1.5}
					strokeLinejoin="round"
				/>
			</svg>
			<div className="flex w-72 max-w-full min-w-0 flex-col items-center gap-2.5 text-center">
				<h2 className="text-lg font-semibold">{t("Who goes first?")}</h2>
				{/* Con hueco fijo: lo de abajo no hace saltar la rueda al cambiar. */}
				<div className="flex min-h-12 w-full min-w-0 flex-col items-center justify-center gap-1">
					{winner ? (
						<p
							className="max-w-full animate-in truncate rounded-full px-4 py-1.5 text-lg font-semibold text-white shadow-lg duration-300 zoom-in-90 fade-in-0"
							style={{ background: winner.color }}
						>
							{stopInfo?.mio
								? t("You go first")
								: t("{quien} goes first", { quien: winner.nombre })}
						</p>
					) : (
						job && (
							<>
								<span className="text-xs text-white/70">{job.fase}</span>
								<Progress value={job.total ? (job.hechas / job.total) * 100 : 0} />
							</>
						)
					)}
				</div>
			</div>
		</div>
	);
}
