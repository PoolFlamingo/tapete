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

/** Green, amber or red depending on how long the round trip takes. */
export function latencyColor(rttMs: number): string {
	if (rttMs < 80) return "text-emerald-400";
	if (rttMs < 200) return "text-amber-400";
	return "text-red-400";
}

/** A player's latency to the host and whether the path is direct or through the relay. */
export function LatencyBadge({ id }: { id: number }) {
	const { t } = useLang();
	const e = useNet((s) => s.enlaces.find((f) => f.jugador === id));
	if (!e) return null;
	const help = e.directo
		? t("{ms} ms · direct", { ms: e.rttMs })
		: t("{ms} ms · via relay", { ms: e.rttMs });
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
 * **The players at the table** (with more than one): their color, name and life;
 * clicking one shows their board. With all at once (Phase G) the miniatures take
 * its place.
 *
 * Without miniatures, with an arrow in progress this list is where the target
 * player is chosen: clicking one marks them and the eye beside shows their
 * board, to aim at one of their cards. Attaching and attaching a note only
 * accept cards: clicking still switches boards.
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
	// The host kicks.
	const canKick = netRole === "anfitrion";
	// With several boards at once, each miniature already carries its name and life.
	if (seats.length < 2 || config.modo !== "unico") return null;
	return (
		<div className="absolute top-2 left-2 z-[7000] flex flex-col gap-1 rounded-xl border border-white/10 bg-black/60 p-1 text-white shadow-lg backdrop-blur-md">
			{spectator && (
				<span className="flex items-center gap-1 px-1.5 text-[10px] text-white/60">
					<Icon icon="lucide:eye" className="size-3" />
					{t("Watching the game")}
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
										// Alt + click: a ping ring on the player, on every screen.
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
											// The ring is the color of their team, if playing by teams.
											boxShadow:
												j.equipo !== null
													? `0 0 0 2px ${teams.find((e) => e.id === j.equipo)?.color ?? "transparent"}`
													: undefined,
										}}
									/>
									<span className="max-w-32 truncate font-medium">
										{id === me ? t("{nombre} (you)", { nombre: j.nombre }) : j.nombre}
									</span>
									{netRole !== null && <LatencyBadge id={id} />}
									{originals[id] && (
										<Icon icon="lucide:languages" className="size-3 text-white/60" />
									)}
									{attackers > 0 && (
										<span
											role="img"
											className="flex shrink-0 items-center gap-0.5 rounded-sm bg-rose-600 px-1 font-semibold tabular-nums"
											aria-label={t("Attacks on {nombre}: {cuantos}", {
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
									{t("Original cards in my language")}
								</ContextMenuItem>
								{canKick && id !== me && !j.eliminado && (
									<ContextMenuItem variant="destructive" onSelect={() => setToKick(id)}>
										<Icon icon="lucide:user-x" />
										{t("Remove from the game")}
									</ContextMenuItem>
								)}
							</ContextualContent>
						</ContextMenu>
						{isTargeting && viewing !== id && (
							<WithTooltip content={t("See {nombre}'s board", { nombre: j.nombre })}>
								<button
									type="button"
									aria-label={t("See {nombre}'s board", { nombre: j.nombre })}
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
				titulo={t("Remove {nombre}?", {
					nombre: toKick !== null ? (players[toKick]?.nombre ?? "") : "",
				})}
				descripcion={t("They will be eliminated from the game and won't be able to rejoin it.")}
				accion={t("Kick##player")}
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
 * If the connection to the host drops: "Reconnecting…", looking for the host
 * that carries on (Phase K) or lost. And, if this app is the host and does not
 * have the majority, that there is no playing until it does.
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
	// After returning from the background, a dropped connection is "coming back", not an error:
	// it is repainted when the deadline ends so that, if it does not return, the real notice appears.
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
					{t("Getting back to the game…")}
				</>
			) : appearance === "reconectando" ? (
				<>
					<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-amber-400" />
					{t("Reconnecting to the host… (attempt {intento})", { intento: attempt })}
				</>
			) : appearance === "buscando" ? (
				<>
					<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-amber-400" />
					{t("The host isn't coming back: trying {nombre}…", { nombre: name ?? "?" })}
				</>
			) : appearance === "perdida" ? (
				<>
					<Icon icon="lucide:wifi-off" className="size-3.5 text-red-400" />
					{t("The connection to the game has been lost.")}
					{netRole === "jugador" && (
						<Button size="sm" onClick={() => void rejoinNet()}>
							{t("Reconnect")}
						</Button>
					)}
					<Button size="sm" variant="secondary" onClick={() => void leave(false)}>
						{t("Exit")}
					</Button>
				</>
			) : (
				<>
					<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-amber-400" />
					{t(
						"Waiting for more than half of the players ({conectados} of {total}): until then, nobody can play.",
						{ conectados: majority?.conectados ?? 0, total: majority?.total ?? 0 },
					)}
					<Button size="sm" variant="secondary" onClick={() => void leave(false)}>
						{t("Exit")}
					</Button>
				</>
			)}
		</div>
	);
}
