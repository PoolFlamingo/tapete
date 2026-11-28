import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { nextAlive, SKIP_WAIT_MS, secondsAbsent } from "../death-logic";
import { useMobileTable } from "../table-format";

/**
 * **Quien se ha ido de la partida** (G8, en red): un aviso con quién falta.
 * Si es a quien le toca jugar, a los 30 s el siguiente jugador ve «Saltar el
 * turno de X» y los demás, quién puede hacerlo. Con la partida en el
 * mulligan, el anfitrión se queda por él con su mano pasado un minuto (lo
 * hace Rust; aquí solo se cuenta).
 */
export function Absentees() {
	const { t } = useLang();
	const mobile = useMobileTable();
	const absentees = useNet((s) => s.ausentes);
	const netRole = useNet((s) => s.papel);
	const seats = useTable(useShallow((s) => s.asientos));
	const players = useTable((s) => s.jugadores);
	const active = useTable((s) => s.general?.turno.activo ?? 0);
	const me = useTable((s) => s.yo ?? 0);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const end = useTable((s) => s.general?.fin != null);
	const [now, setNow] = useState(() => Date.now());
	// Cada aviso se pliega a una pastilla (tapa el campo y quien se fue puede tardar en volver).
	const [collapsedIds, setCollapsedIds] = useState<number[]>([]);
	useEffect(() => {
		if (absentees.length === 0) return;
		const id = window.setInterval(() => setNow(Date.now()), 1000);
		return () => window.clearInterval(id);
	}, [absentees.length]);
	const rows = absentees.filter((a) => players[a.jugador] && players[a.jugador]?.eliminado == null);
	if (netRole === null || end || rows.length === 0) return null;
	// Lo salta el siguiente que sigue en la partida y conectado (si el de después
	// también se fue, nadie podría).
	const living = seats.filter(
		(id) => players[id]?.eliminado == null && !absentees.some((a) => a.jugador === id),
	);
	const next = nextAlive(seats, living, active);
	return (
		<div
			className={cn(
				"absolute right-3 z-[7500] flex max-w-72 flex-col gap-1.5",
				// En el móvil, «Pasar turno» ocupa la esquina de arriba a la derecha.
				mobile ? "top-[4.5rem]" : "top-14",
			)}
		>
			{rows.map((a) => {
				const who = players[a.jugador]?.nombre ?? "";
				const secs = secondsAbsent(a.haceMs, a.visto, now);
				const isTheirTurn = a.jugador === active && !mulligan;
				const canSkip = isTheirTurn && secs * 1000 >= SKIP_WAIT_MS;
				// Si me toca saltar su turno, el aviso se abre aunque estuviera plegado.
				const canSkipToMe = canSkip && next === me && netRole !== "espectador";
				if (collapsedIds.includes(a.jugador) && !canSkipToMe) {
					return (
						<button
							key={a.jugador}
							type="button"
							aria-label={t("{quien} is disconnected.", { quien: who })}
							onClick={() => setCollapsedIds(collapsedIds.filter((x) => x !== a.jugador))}
							className="flex h-8 items-center gap-1.5 self-end rounded-full border border-amber-500/40 bg-black/85 px-2.5 text-[11px] text-white shadow-lg backdrop-blur-md"
						>
							<Icon icon="lucide:user-x" className="size-3.5 shrink-0 text-amber-400" />
							<span className="max-w-24 truncate">{who}</span>
						</button>
					);
				}
				return (
					<div
						key={a.jugador}
						className="flex flex-col gap-1.5 rounded-xl border border-amber-500/40 bg-black/85 p-2.5 text-xs text-white shadow-lg backdrop-blur-md"
					>
						<div className="flex items-center gap-2">
							<Icon icon="lucide:user-x" className="size-3.5 shrink-0 text-amber-400" />
							<span className="min-w-0 flex-1">
								{t("{quien} is disconnected.", { quien: who })}
							</span>
							<button
								type="button"
								aria-label={t("Collapse the notice")}
								onClick={() => setCollapsedIds([...collapsedIds, a.jugador])}
								className="-m-1 flex size-7 shrink-0 items-center justify-center rounded-md text-white/70 hover:bg-white/10 hover:text-white"
							>
								<Icon icon="lucide:minus" className="size-4" />
							</button>
						</div>
						{mulligan && (
							<p className="text-white/70">
								{t("They will keep their hand if they don't come back.")}
							</p>
						)}
						{isTheirTurn && !canSkip && (
							<p className="flex items-center gap-1.5 text-white/70">
								<Icon icon="lucide:loader-2" className="size-3 animate-spin" />
								{t("Their turn can be skipped in {segundos} s.", {
									segundos: Math.max(0, Math.ceil(SKIP_WAIT_MS / 1000) - secs),
								})}
							</p>
						)}
						{canSkip &&
							(canSkipToMe ? (
								<Button
									size="sm"
									onClick={() => void perform({ que: "saltarTurno", jugador: a.jugador })}
								>
									{t("Skip {quien}'s turn", { quien: who })}
								</Button>
							) : (
								next !== null && (
									<p className="text-white/70">
										{t("{quien} can skip their turn.", {
											quien: players[next]?.nombre ?? "",
										})}
									</p>
								)
							))}
					</div>
				);
			})}
		</div>
	);
}
