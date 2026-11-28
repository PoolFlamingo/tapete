import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { ConfirmDialog } from "@/components/confirm";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
import { Button } from "@/components/ui/button";
import { ContextMenu, ContextMenuItem, ContextMenuTrigger } from "@/components/ui/context-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { useOriginals } from "@/stores/originals-store";
import { boardOf, NONE, useTable } from "@/stores/table-store";
import { attackersOf } from "../arrow-logic";
import { useBoardLayout } from "../board-layout-selector";
import { leave } from "../connection";
import { sendPing } from "../live/emit";
import { toggleOriginals } from "../originals";
import { useScreen } from "../screen";
import { choosePlayer } from "../targeting";
import { viewPlayer } from "../viewing";
import { connectionLook } from "./connection-logic";
import { rejoinNet } from "./net-connection";

/** Verde, ámbar o rojo según lo que tarda el ida y vuelta. */
export function latencyColor(rttMs: number): string {
	if (rttMs < 80) return "text-emerald-400";
	if (rttMs < 200) return "text-amber-400";
	return "text-red-400";
}

/** La latencia de un jugador con el anfitrión y si el camino es directo o por el relé. */
export function LatencyBadge({ id }: { id: number }) {
	const { t } = useLang();
	const e = useNet((s) => s.enlaces.find((f) => f.jugador === id));
	if (!e) return null;
	const help = e.directo
		? t("{ms} ms · directo", { ms: e.rttMs })
		: t("{ms} ms · por relé", { ms: e.rttMs });
	return (
		<TapHelp ayuda={help}>
			<span
				className={cn("flex items-center gap-0.5 text-[10px] tabular-nums", latencyColor(e.rttMs))}
			>
				<Icon icon="lucide:wifi" className={cn("size-3", !e.directo && "opacity-60")} />
				{e.rttMs}
			</span>
		</TapHelp>
	);
}

/**
 * **Los jugadores de la mesa** (con más de uno): su color, su nombre y su
 * vida; pulsar uno enseña su tablero. Con todos a la vez (Fase G) las
 * miniaturas ocupan su lugar.
 *
 * Sin miniaturas, con una flecha en marcha esta lista es donde se elige al
 * jugador objetivo: pulsar a uno lo marca y el ojo de al lado enseña su tablero,
 * para apuntar a una de sus cartas. Adjuntar y atar una nota solo admiten cartas:
 * pulsar sigue cambiando de tablero.
 */
export function BoardSelector() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.asientos));
	const players = useTable((s) => s.jugadores);
	const me = useTable((s) => s.yo);
	const viewing = useTable(boardOf);
	const netRole = useNet((s) => s.papel);
	const spectator = netRole === "espectador";
	const pings = useLive((s) => s.senales);
	const originals = useOriginals((s) => s.modos);
	const teams = useTable((s) => s.general?.equipos ?? NONE);
	const { config } = useBoardLayout();
	const arrows = useTable((s) => s.general?.flechas ?? NONE);
	const cards = useTable((s) => s.cartas);
	const isTargeting = useScreen((s) => s.modo?.tipo === "flecha");
	const [toKick, setToKick] = useState<number | null>(null);
	// Expulsa el anfitrión.
	const canKick = netRole === "anfitrion";
	// Con varios tableros a la vez, cada miniatura ya lleva su nombre y su vida.
	if (seats.length < 2 || config.modo !== "unico") return null;
	return (
		<div className="absolute top-2 left-2 z-[7000] flex flex-col gap-1 rounded-xl border border-white/10 bg-black/60 p-1 text-white shadow-lg backdrop-blur-md">
			{spectator && (
				<span className="flex items-center gap-1 px-1.5 text-[10px] text-white/60">
					<Icon icon="lucide:eye" className="size-3" />
					{t("Mirando la partida")}
				</span>
			)}
			{seats.map((id) => {
				const j = players[id];
				if (!j) return null;
				const attackers = attackersOf(arrows, cards, id);
				return (
					<div key={id} className="flex items-stretch gap-1">
						<ContextMenu>
							<ContextMenuTrigger asChild>
								<button
									type="button"
									onClick={(e) => {
										if (choosePlayer(id, t)) return;
										// Alt + clic: un aro de aviso sobre el jugador, en todas las pantallas.
										if (e.altKey && netRole !== null) sendPing(null, id);
										else void viewPlayer(id);
									}}
									className={cn(
										"flex min-w-0 flex-1 items-center gap-1.5 rounded-lg px-1.5 py-1 text-left text-xs transition hover:bg-white/10",
										viewing === id && "bg-white/15",
										j.eliminado && "opacity-50",
										pings.some((s) => s.a === id) && "animate-pulse ring-2 ring-primary",
										isTargeting && "cursor-crosshair bg-primary/30 hover:bg-primary/50",
									)}
								>
									<span
										className="size-2.5 shrink-0 rounded-full"
										style={{
											background: j.color,
											// El aro es el color de su equipo, si juega por equipos.
											boxShadow:
												j.equipo !== null
													? `0 0 0 2px ${teams.find((e) => e.id === j.equipo)?.color ?? "transparent"}`
													: undefined,
										}}
									/>
									<span className="max-w-32 truncate font-medium">
										{id === me ? t("{nombre} (tú)", { nombre: j.nombre }) : j.nombre}
									</span>
									{netRole !== null && <LatencyBadge id={id} />}
									{originals[id] && (
										<Icon icon="lucide:languages" className="size-3 text-white/60" />
									)}
									{attackers > 0 && (
										<span
											role="img"
											className="flex shrink-0 items-center gap-0.5 rounded-sm bg-rose-600 px-1 font-semibold tabular-nums"
											aria-label={t("Ataques contra {nombre}: {cuantos}", {
												nombre: j.nombre,
												cuantos: attackers,
											})}
										>
											<Icon icon="game-icons:crossed-swords" className="size-3" />
											{attackers}
										</span>
									)}
									<span className="ml-auto flex items-center gap-0.5 pl-1.5 text-white/70 tabular-nums">
										<Icon icon="game-icons:hearts" className="size-3" />
										{j.vida}
									</span>
								</button>
							</ContextMenuTrigger>
							<ContextualContent className="w-64 text-xs">
								<ContextMenuItem onSelect={() => toggleOriginals(id)}>
									<Icon icon="lucide:languages" />
									{originals[id] ? "✓ " : ""}
									{t("Cartas originales en mi idioma")}
								</ContextMenuItem>
								{canKick && id !== me && !j.eliminado && (
									<ContextMenuItem variant="destructive" onSelect={() => setToKick(id)}>
										<Icon icon="lucide:user-x" />
										{t("Expulsar de la partida")}
									</ContextMenuItem>
								)}
							</ContextualContent>
						</ContextMenu>
						{isTargeting && viewing !== id && (
							<WithTooltip content={t("Ver el tablero de {nombre}", { nombre: j.nombre })}>
								<button
									type="button"
									aria-label={t("Ver el tablero de {nombre}", { nombre: j.nombre })}
									onClick={() => void viewPlayer(id)}
									className="flex w-7 shrink-0 items-center justify-center rounded-lg bg-white/10 hover:bg-white/20"
								>
									<Icon icon="lucide:eye" className="size-3.5" />
								</button>
							</WithTooltip>
						)}
					</div>
				);
			})}
			<ConfirmDialog
				abierto={toKick !== null}
				onCerrar={() => setToKick(null)}
				titulo={t("¿Expulsar a {nombre}?", {
					nombre: toKick !== null ? (players[toKick]?.nombre ?? "") : "",
				})}
				descripcion={t("Quedará eliminado de la partida y no podrá volver a entrar en ella.")}
				accion={t("Expulsar")}
				destructiva
				onConfirmar={() => {
					if (toKick !== null) void call("net_kick", { player: toKick });
					setToKick(null);
				}}
			/>
		</div>
	);
}

/**
 * Si la conexión con el anfitrión se corta: «Reconectando…», buscando al
 * anfitrión que sigue (Fase K) o perdida. Y, si esta app es el anfitrión y no
 * tiene la mayoría, que no se juega hasta tenerla.
 */
export function ConnectionNotice() {
	const { t } = useLang();
	const connection = useNet((s) => s.conexion);
	const attempt = useNet((s) => s.intento);
	const candidate = useNet((s) => s.candidato);
	const majority = useNet((s) => s.mayoria);
	const netRole = useNet((s) => s.papel);
	const rejoiningUntil = useNet((s) => s.volviendoHasta);
	const name = useTable((s) => (candidate !== null ? s.jugadores[candidate]?.nombre : undefined));
	const noMajority = netRole === "anfitrion" && majority !== null && !majority.activa;
	// Tras volver de segundo plano, una conexión cortada es «volviendo», no un error:
	// se repinta al acabarse el plazo para que, si no vuelve, salga el aviso de verdad.
	const [now, setNow] = useState(() => Date.now());
	useEffect(() => {
		const remaining = rejoiningUntil - Date.now();
		if (remaining <= 0) return;
		setNow(Date.now());
		const id = window.setTimeout(() => setNow(Date.now()), remaining + 50);
		return () => window.clearTimeout(id);
	}, [rejoiningUntil]);
	const appearance = connectionLook(connection, rejoiningUntil, now);
	if (appearance === "conectada" && !noMajority) return null;
	return (
		<div className="absolute top-14 left-1/2 z-[7500] flex max-w-[94%] -translate-x-1/2 flex-wrap items-center justify-center gap-2.5 rounded-xl border border-amber-500/40 bg-black/80 px-2.5 py-1.5 text-xs text-white shadow-lg backdrop-blur-md">
			{appearance === "volviendo" ? (
				<>
					<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-amber-400" />
					{t("Volviendo a la partida…")}
				</>
			) : appearance === "reconectando" ? (
				<>
					<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-amber-400" />
					{t("Reconectando con el anfitrión… (intento {intento})", { intento: attempt })}
				</>
			) : appearance === "buscando" ? (
				<>
					<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-amber-400" />
					{t("El anfitrión no vuelve: probando con {nombre}…", { nombre: name ?? "?" })}
				</>
			) : appearance === "perdida" ? (
				<>
					<Icon icon="lucide:wifi-off" className="size-3.5 text-red-400" />
					{t("Se ha perdido la conexión con la partida.")}
					{netRole === "jugador" && (
						<Button size="sm" onClick={() => void rejoinNet()}>
							{t("Volver a conectar")}
						</Button>
					)}
					<Button size="sm" variant="secondary" onClick={() => void leave(false)}>
						{t("Salir")}
					</Button>
				</>
			) : (
				<>
					<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-amber-400" />
					{t(
						"Esperando a más de la mitad de los jugadores ({conectados} de {total}): hasta entonces no se juega.",
						{ conectados: majority?.conectados ?? 0, total: majority?.total ?? 0 },
					)}
					<Button size="sm" variant="secondary" onClick={() => void leave(false)}>
						{t("Salir")}
					</Button>
				</>
			)}
		</div>
	);
}
