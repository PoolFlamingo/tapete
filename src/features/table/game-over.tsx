import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { GameSummary } from "@/bindings/GameSummary";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { leave } from "./connection";
import { WIN_METHODS } from "./dialogs/finish";
import { formatDuration } from "./game-end-logic";
import { useMatch } from "./matches";
import { viewCurrentReplay } from "./replay";
import { SideboardDialog } from "./sideboard-dialog";

/** El resumen de la partida (puestos, rondas, duración), pedido a Rust al terminar. */
export function useSummary(): GameSummary | null {
	const end = useTable((s) => s.general?.fin ?? null);
	const [r, setR] = useState<GameSummary | null>(null);
	useEffect(() => {
		if (!end) return setR(null);
		let alive = true;
		call("table_summary")
			.then((x) => alive && setR(x))
			.catch(() => alive && setR(null));
		return () => {
			alive = false;
		};
	}, [end]);
	return r;
}

/**
 * **Al terminar** (`capturas/pablo/21`): quién ganó y cómo, cómo quedó cada
 * uno (y quién lo eliminó), cuánto duró, y otra partida o salir.
 */
export function GameOver() {
	const { t } = useLang();
	const end = useTable((s) => s.general?.fin ?? null);
	const players = useTable((s) => s.jugadores);
	const seats = useTable(useShallow((s) => s.asientos));
	const currentMatch = useMatch();
	const summary = useSummary();
	// En red, la siguiente partida del encuentro la abre el anfitrión; el
	// invitado solo cambia su banquillo.
	const isGuest = useNet((s) => s.papel) === "jugador";
	const [hidden, setHidden] = useState(false);
	const [sideboard, setSideboard] = useState(false);
	useEffect(() => {
		if (end) setHidden(false);
	}, [end]);
	// Escape lo aparta para ver la mesa (como «Ver la mesa»).
	useEffect(() => {
		if (!end || hidden) return;
		const keyName = (e: KeyboardEvent) => e.key === "Escape" && setHidden(true);
		window.addEventListener("keydown", keyName);
		return () => window.removeEventListener("keydown", keyName);
	}, [end, hidden]);
	if (!end) return null;
	// Apartado: un botón para volver al resultado (y a «Otra partida»).
	if (hidden && !sideboard)
		return (
			<div className="absolute bottom-3 left-1/2 z-[8800] -translate-x-1/2">
				<Button size="sm" className="rounded-full shadow-lg" onClick={() => setHidden(false)}>
					<Icon icon="game-icons:checkered-flag" className="size-4" />
					{t("Ver el resultado")}
				</Button>
			</div>
		);
	const name = (g: number) => players[g]?.nombre ?? "?";
	const winners = end.ganadores.map(name);
	const how = WIN_METHODS.find((c) => c.valor === end.como)?.nombre ?? "";
	const state = currentMatch?.estado ?? null;
	const decides = state?.terminado ?? false;
	return (
		<div className="absolute inset-0 z-[8800] flex items-center justify-center bg-black/60 backdrop-blur-sm">
			<div className="flex max-h-[96%] w-[34rem] max-w-[94%] flex-col items-center gap-2.5 rounded-xl border bg-card p-2.5 py-4 text-center shadow-2xl">
				<Icon icon="game-icons:checkered-flag" className="size-6 text-primary" />
				<h2 className="text-base font-semibold">
					{winners.length === 0
						? seats.length > 1
							? t("Empate")
							: t("Ganó el rival")
						: t("Ganó {quien}", { quien: winners.join(", ") })}
				</h2>
				<p className="text-xs text-muted-foreground">{t(how)}</p>
				{/* Con muchos jugadores y la pantalla baja (un móvil de lado), el resumen se desplaza. */}
				<ScrollArea className="min-h-0 w-full" viewportClassName="max-h-[55dvh]">
					<div className="flex flex-col items-center gap-2.5 p-0.5">
						{end.nota && <p className="text-xs">{end.nota}</p>}
						{summary && seats.length > 1 && (
							<div className="flex w-full flex-col gap-0.5 rounded-lg border bg-background/40 p-2 text-xs">
								{summary.puestos.map((p) => {
									const j = players[p.jugador];
									return (
										<div key={p.jugador} className="flex items-center justify-between gap-2">
											<span className="flex min-w-0 items-center gap-1.5">
												<span className="w-16 shrink-0 text-left whitespace-nowrap text-muted-foreground tabular-nums">
													{t("Puesto {puesto}", { puesto: p.puesto })}
												</span>
												<span
													className="size-2.5 shrink-0 rounded-full"
													style={{ background: j?.color }}
												/>
												<span className="truncate">{name(p.jugador)}</span>
											</span>
											<span className="shrink-0 text-muted-foreground">
												{p.ronda === null
													? t("Sigue en pie")
													: p.por === null
														? t("Fuera en la ronda {r}", { r: p.ronda })
														: t("Fuera en la ronda {r}, por {quien}", {
																r: p.ronda,
																quien: name(p.por),
															})}
											</span>
										</div>
									);
								})}
							</div>
						)}
						{summary && (
							<p className="text-[11px] text-muted-foreground tabular-nums">
								{t("Rondas: {rondas} · Duración: {duracion}", {
									rondas: summary.rondas,
									duracion: formatDuration(summary.duracionMs),
								})}
							</p>
						)}
						{state && (
							<div className="flex w-full flex-col gap-1 rounded-lg border bg-background/40 p-2 text-xs">
								<span className="text-muted-foreground">
									{t("Al mejor de {total}: partida {actual}", {
										total: state.alMejorDe,
										actual: state.jugadas,
									})}
								</span>
								<span className="flex flex-wrap justify-center gap-x-4 gap-y-0.5 tabular-nums">
									{seats.map((id) => (
										<span key={id}>
											{name(id)}: <b>{state.marcador[id] ?? 0}</b>
										</span>
									))}
								</span>
								{decides && (
									<b className="text-primary">
										{state.ganadores.length === 0
											? t("El encuentro acaba en tablas")
											: t("Gana el encuentro {quien}", {
													quien: state.ganadores.map(name).join(", "),
												})}
									</b>
								)}
							</div>
						)}
					</div>
				</ScrollArea>
				<div className="flex flex-wrap justify-center gap-2.5">
					<Button variant="outline" autoFocus onClick={() => setHidden(true)}>
						{t("Ver la mesa")}
					</Button>
					<Button variant="outline" onClick={() => void viewCurrentReplay()}>
						<Icon icon="lucide:history" className="size-4" />
						{t("Ver repetición")}
					</Button>
					<Button variant="outline" onClick={() => void leave(false)}>
						<Icon icon="lucide:log-out" className="size-4" />
						{t("Salir")}
					</Button>
					{state
						? !decides &&
							(isGuest ? (
								<Button variant="outline" onClick={() => setSideboard(true)}>
									<Icon icon="lucide:rotate-ccw" className="size-4" />
									{t("Banquillo")}
								</Button>
							) : (
								<Button onClick={() => setSideboard(true)}>
									<Icon icon="lucide:rotate-ccw" className="size-4" />
									{t("Siguiente partida")}
								</Button>
							))
						: // Otra partida la empieza el anfitrión (Rust no se la hace a un invitado).
							!isGuest && (
								<Button onClick={() => void perform({ que: "reiniciar" })}>
									<Icon icon="lucide:rotate-ccw" className="size-4" />
									{t("Otra partida")}
								</Button>
							)}
				</div>
			</div>
			{sideboard && <SideboardDialog onCerrar={() => setSideboard(false)} />}
		</div>
	);
}
