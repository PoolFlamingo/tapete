import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { useShallow } from "zustand/react/shallow";
import type { Cause } from "@/bindings/Cause";
import type { PlayerId } from "@/bindings/PlayerId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { useDamageSource } from "./damage-source";
import { causeKey, defaultEliminator, LOG_WAIT_MS } from "./death-logic";
import { standingWinners } from "./game-end-logic";
import { useScreen } from "./screen";

const NOBODY = "nadie";

/** El motivo, con la cifra que lo causa (la que ve la mesa del jugador). */
function useReason() {
	const { t } = useLang();
	const players = useTable((s) => s.jugadores);
	return (id: PlayerId, c: Cause): string => {
		const j = players[id];
		switch (c.tipo) {
			case "vida":
				return t("Vida a 0 o menos.");
			case "veneno":
				return t("Veneno: {cuantos}", { cuantos: j?.veneno ?? 0 });
			case "comandante":
				return t("Daño de comandante: {cuantos}", {
					cuantos: j?.danoComandante[c.carta] ?? 0,
				});
		}
	};
}

/**
 * **La muerte, confirmada por quien muere** (G8). Rust avisa de que alguien
 * llegó a 0 vidas, al límite de veneno o al de un comandante
 * (`VistaJugador.fueraDeJuego`) y esa persona confirma «¿Estás fuera?» (y por
 * quién). En una partida local, quien juega confirma por cada asiento. Para
 * los demás, en red, es un aviso que no bloquea: pasados 15 s sin respuesta,
 * cualquiera puede apuntar su muerte. Con la ayuda «Avisar a 0 vidas» apagada,
 * no hay nada de esto.
 */
export function Eliminations() {
	const notify = useTable((s) => s.opciones?.ayudas.avisarVidaCero ?? false);
	const end = useTable((s) => s.general?.fin != null);
	const spectator = useNet((s) => s.papel === "espectador");
	if (!notify || end || spectator) return null;
	return (
		<>
			<ConfirmElimination />
			<OthersNotices />
			<LastStanding />
		</>
	);
}

function useControlled(): PlayerId[] {
	const seats = useTable(useShallow((s) => s.asientos));
	const me = useTable((s) => s.yo ?? 0);
	const online = useNet((s) => s.papel !== null);
	return online ? seats.filter((id) => id === me) : seats;
}

function ConfirmElimination() {
	const { t } = useLang();
	const reasonFor = useReason();
	const controlledPlayers = useControlled();
	const players = useTable((s) => s.jugadores);
	const seats = useTable(useShallow((s) => s.asientos));
	const active = useTable((s) => s.general?.turno.activo ?? 0);
	const me = useTable((s) => s.yo ?? 0);
	const last = useDamageSource((s) => s.ultimo);
	// «Sigo en juego»: no se vuelve a preguntar por lo mismo (hasta que cambie el motivo).
	const [dismissed, setDismissed] = useState<Record<number, string>>({});
	const [chosen, setChosen] = useState<{ jugador: PlayerId; por: PlayerId | null } | null>(null);

	useEffect(() => {
		setDismissed((d) => {
			let handleChange = false;
			const n = { ...d };
			for (const id of Object.keys(d).map(Number)) {
				if (players[id]?.fueraDeJuego == null) {
					delete n[id];
					handleChange = true;
				}
			}
			return handleChange ? n : d;
		});
	}, [players]);

	const pending = controlledPlayers.find((id) => {
		const c = players[id]?.fueraDeJuego;
		return c != null && players[id]?.eliminado == null && dismissed[id] !== causeKey(c);
	});
	if (pending === undefined) return null;
	const j = players[pending];
	const cause = j?.fueraDeJuego;
	if (!j || !cause) return null;
	const living = seats.filter((id) => players[id]?.eliminado == null);
	const fallback = defaultEliminator({
		causa: cause,
		jugador: pending,
		activo: active,
		ultimoDano: last[pending],
		vivos: living,
	});
	const by = chosen?.jugador === pending ? chosen.por : fallback;
	const others = living.filter((id) => id !== pending);
	const isMe = pending === me && useNet.getState().papel !== null;
	return (
		<Dialog
			open
			onOpenChange={(o) => {
				if (!o) setDismissed((d) => ({ ...d, [pending]: causeKey(cause) }));
			}}
		>
			<AdaptiveDialog className="sm:max-w-sm" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle className="flex items-center gap-2">
						<Icon icon="game-icons:death-skull" className="size-4 text-rose-400" />
						{isMe
							? t("¿Confirmas que estás fuera?")
							: t("¿Confirmas que {quien} está fuera?", { quien: j.nombre })}
					</DialogTitle>
					<DialogDescription>{reasonFor(pending, cause)}</DialogDescription>
				</DialogHeader>
				{others.length > 0 && (
					<div className="flex items-center justify-between gap-2.5 text-xs">
						<span>{t("Eliminado por")}</span>
						<SelectField<string>
							valor={by === null ? NOBODY : String(by)}
							onChange={(v) =>
								setChosen({ jugador: pending, por: v === NOBODY ? null : Number(v) })
							}
							opciones={[
								{ valor: NOBODY, etiqueta: t("Nadie en concreto") },
								...others.map((id) => ({
									valor: String(id),
									etiqueta: players[id]?.nombre ?? "",
								})),
							]}
							ancho="w-44"
						/>
					</div>
				)}
				<DialogFooter>
					<Button
						variant="outline"
						onClick={() => setDismissed((d) => ({ ...d, [pending]: causeKey(cause) }))}
					>
						{t("Sigo en juego")}
					</Button>
					<Button
						variant="destructive"
						onClick={() => void perform({ que: "eliminar", jugador: pending, por: by })}
					>
						<Icon icon="game-icons:death-skull" className="size-4" />
						{isMe ? t("Estoy fuera") : t("Está fuera")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * En red, los avisos de los otros: al llegar un jugador a un límite sale un
 * aviso y, a los 15 s sin que él lo confirme, el aviso ofrece apuntarlo.
 */
function OthersNotices() {
	const { t } = useLang();
	const reasonFor = useReason();
	const online = useNet((s) => s.papel !== null);
	const me = useTable((s) => s.yo ?? 0);
	const seats = useTable(useShallow((s) => s.asientos));
	const players = useTable((s) => s.jugadores);
	const active = useTable((s) => s.general?.turno.activo ?? 0);
	const timers = useRef<Map<number, number>>(new Map());
	const notifiedPlayers = useRef<Map<number, string>>(new Map());

	useEffect(() => {
		if (!online) return;
		const living = seats.filter((id) => players[id]?.eliminado == null);
		for (const id of seats) {
			if (id === me) continue;
			const j = players[id];
			const c = j?.fueraDeJuego;
			const key = c && j?.eliminado == null ? causeKey(c) : null;
			if (key === null || !c || !j) {
				if (notifiedPlayers.current.has(id)) {
					notifiedPlayers.current.delete(id);
					toast.dismiss(`muerte-${id}`);
					const r = timers.current.get(id);
					if (r !== undefined) window.clearTimeout(r);
					timers.current.delete(id);
				}
				continue;
			}
			if (notifiedPlayers.current.get(id) === key) continue;
			notifiedPlayers.current.set(id, key);
			toast.warning(
				t("{quien} ha llegado a un límite. {motivo}", {
					quien: j.nombre,
					motivo: reasonFor(id, c),
				}),
				{ id: `muerte-${id}`, duration: LOG_WAIT_MS },
			);
			const oldIndex = timers.current.get(id);
			if (oldIndex !== undefined) window.clearTimeout(oldIndex);
			timers.current.set(
				id,
				window.setTimeout(() => {
					const m = useTable.getState();
					const by = defaultEliminator({
						causa: c,
						jugador: id,
						activo: m.general?.turno.activo ?? active,
						ultimoDano: undefined,
						vivos: living,
					});
					toast.warning(
						t("{quien} no ha confirmado si está fuera. ¿Lo apuntas?", { quien: j.nombre }),
						{
							id: `muerte-${id}`,
							duration: Number.POSITIVE_INFINITY,
							action: {
								label: t("Apuntar que está fuera"),
								onClick: () => void perform({ que: "eliminar", jugador: id, por: by }),
							},
						},
					);
				}, LOG_WAIT_MS),
			);
		}
	}, [online, me, seats, players, active, t, reasonFor]);

	useEffect(
		() => () => {
			for (const r of timers.current.values()) window.clearTimeout(r);
			timers.current.clear();
		},
		[],
	);
	return null;
}

/**
 * Cuando solo queda uno en pie (o un equipo), propone terminar la partida con
 * él ya marcado como ganador. Una vez por cada vez que ocurre; si se deshace
 * la muerte, el aviso se va.
 */
function LastStanding() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.asientos));
	const players = useTable((s) => s.jugadores);
	// Terminar la partida de todos es del anfitrión (y de la partida local).
	const canManage = useNet((s) => s.papel === null || s.papel === "anfitrion");
	const notified = useRef<string>("");
	useEffect(() => {
		if (!canManage) return;
		const wins = standingWinners(seats, (id) => {
			const j = players[id];
			return j ? { eliminado: j.eliminado != null, equipo: j.equipo } : undefined;
		});
		const key = wins.join(",");
		if (key === notified.current) return;
		notified.current = key;
		if (wins.length === 0) {
			toast.dismiss("solo-queda");
			return;
		}
		toast(
			t("Solo queda {quien} en pie. ¿Terminas la partida?", {
				quien: wins.map((id) => players[id]?.nombre ?? "?").join(", "),
			}),
			{
				id: "solo-queda",
				duration: Number.POSITIVE_INFINITY,
				action: {
					label: t("Terminar la partida"),
					onClick: () => useScreen.getState().abrir({ tipo: "terminar" }),
				},
				cancel: { label: t("Seguir jugando"), onClick: () => {} },
			},
		);
	}, [seats, players, t, canManage]);
	useEffect(() => () => void toast.dismiss("solo-queda"), []);
	return null;
}
