import { useState } from "react";
import type { Intensity } from "@/bindings/Intensity";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "../actions";
import { useGhostCardHover } from "./ghost-preview";
import { HowItWorks } from "./how-it-works";
import { INTENSITIES, intensityName, summary } from "./texts";

const NONE: never[] = [];

/** El nombre de la carta de una reacción: al pasar el ratón sale en grande. */
function PointableName({ nombre: name }: { nombre: string }) {
	const hover = useGhostCardHover(name);
	return (
		<p className="w-fit max-w-full cursor-zoom-in truncate font-medium" {...hover}>
			{name}
		</p>
	);
}

/**
 * **El botón «Sparring»** de la barra (`capturas/pablo/00.jpg`,
 * `capturas/playgroup/83-sparring-panel.jpg`): la intensidad, y al abrirlo el
 * panel con la intensidad, las reacciones de esta partida y «Cómo funciona».
 * Solo en solitario. Cambiar la intensidad vale desde la siguiente ocasión.
 *
 * `compacto` (la barra del móvil): solo el fantasma, de color si está encendido; la
 * intensidad se lee al abrirlo.
 */
export function SparringButton({ compacto: compact = false }: { compacto?: boolean }) {
	const { t } = useLang();
	const solo = useTable((s) => s.asientos.length === 1);
	const intensity = useTable((s) => s.general?.sparring.intensidad ?? "apagado");
	const reactions = useTable((s) => s.general?.sparring.reacciones ?? NONE);
	const cards = useTable((s) => s.cartas);
	const [howItWorks, setHowItWorks] = useState<"no" | "ver" | "primera">("no");
	if (!solo) return null;

	const choose = (i: Intensity) => {
		void perform({ que: "intensidadSparring", intensidad: i });
		const ui = useUi.getState();
		if (i !== "apagado" && !ui.mesa.sparringVisto) {
			ui.setMesa({ sparringVisto: true });
			setHowItWorks("primera");
		}
	};
	const isOn = intensity !== "apagado";
	const name = (id: number | undefined) =>
		id === undefined ? "" : (cards[id]?.origen?.nombre ?? t("una carta"));

	return (
		<>
			<Popover>
				<PopoverTrigger asChild>
					<button
						type="button"
						aria-label={compact ? `${t("Sparring")}: ${intensityName(intensity, t)}` : undefined}
						className={cn(
							"flex items-center rounded-lg border text-left uppercase",
							compact ? "size-9 justify-center" : "h-7 gap-1.5 px-2 [[data-tactil]_&]:h-11",
							isOn
								? "border-primary/60 bg-primary/15 text-primary"
								: "border-white/15 text-white/80 hover:bg-white/10",
						)}
						data-tutorial="mesa-sparring"
					>
						<Icon
							icon="game-icons:ghost"
							className={cn("shrink-0", compact ? "size-[1.125rem]" : "size-3.5")}
						/>
						{!compact && (
							<span className="flex flex-col leading-none">
								<span className="text-[10px] font-semibold">{t("Sparring")}</span>
								<span className={cn("text-[9px]", !isOn && "text-white/50")}>
									{intensityName(intensity, t)}
								</span>
							</span>
						)}
					</button>
				</PopoverTrigger>
				<PopoverContent align="end" className="flex w-80 flex-col gap-2.5 text-xs">
					<p className="text-muted-foreground">
						{t(
							"Un rival fantasma responde a algunas de tus jugadas con contrahechizos, eliminaciones y barridos.",
						)}
					</p>
					<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
						{t("Intensidad")}
					</h4>
					<div className="flex flex-wrap gap-1.5">
						{INTENSITIES.map((i) => (
							<button
								key={i.valor}
								type="button"
								onClick={() => choose(i.valor)}
								className={cn(
									"rounded-full border px-2.5 py-1",
									i.valor === intensity
										? "border-primary bg-primary/15 font-semibold text-primary"
										: "hover:bg-muted",
								)}
							>
								{t(i.nombre)}
							</button>
						))}
					</div>
					<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
						{t("Reacciones de esta partida")}
					</h4>
					{reactions.length === 0 ? (
						<p className="text-muted-foreground">
							{t(
								"Todavía ninguna. Sigue jugando y el fantasma responderá a algunas de tus jugadas.",
							)}
						</p>
					) : (
						<ScrollArea viewportClassName="max-h-56">
							<ul className="flex flex-col gap-1.5 p-1">
								{[...reactions].reverse().map((r) => (
									<li
										key={r.reaccion.id}
										className="flex items-center gap-2 rounded-md border bg-muted/40 px-2 py-1.5"
									>
										<div className="min-w-0 flex-1">
											<PointableName nombre={r.reaccion.carta.nombre} />
											<p className="truncate text-muted-foreground">
												{summary(r.reaccion, name(r.reaccion.objetivo[0]), t)}
											</p>
										</div>
										<span className="rounded border px-1 font-mono text-[10px]">
											{t("R{ronda}", { ronda: r.ronda })}
										</span>
										<span
											className={cn(
												"text-[10px] font-semibold uppercase",
												r.decision === "aceptar" ? "text-orange-500" : "text-muted-foreground",
											)}
										>
											{r.decision === "aceptar"
												? t("Resuelta")
												: r.decision === "teniaRespuesta"
													? t("Tenías respuesta")
													: r.decision === "noAplica"
														? t("No aplicaba")
														: t("Pendiente")}
										</span>
									</li>
								))}
							</ul>
						</ScrollArea>
					)}
					<button
						type="button"
						onClick={() => setHowItWorks("ver")}
						className="self-start font-semibold text-primary uppercase underline-offset-2 hover:underline"
					>
						{t("Cómo funciona")}
					</button>
				</PopoverContent>
			</Popover>
			<HowItWorks
				abierto={howItWorks !== "no"}
				primeraVez={howItWorks === "primera"}
				onCerrar={() => setHowItWorks("no")}
			/>
		</>
	);
}
