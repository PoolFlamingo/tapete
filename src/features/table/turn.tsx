import { useEffect, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { NetRole } from "@/bindings/NetRole";
import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, type Table, useTable } from "@/stores/table-store";

/** How long the "turn of…" notice in the center lasts, in ms (the same as its animation). */
const TURN_NOTICE_MS = 1800;

/** Who is being waited on: whoever has the turn or, before the first, whoever will start. */
export type ActivePlayerInfo = {
	id: number;
	nombre: string;
	color: string;
	/** The first turn has not started yet. */
	empezando: boolean;
	mio: boolean;
};

/**
 * Who is playing, or `null` if there is nothing to point out: in solitaire it is
 * always one, and with the game over it is nobody's. "Mine" only exists over the
 * network: in a local game, "me" is the player being viewed, and in any case the
 * name is said.
 */
export function whoPlays(
	m: Pick<Table, "general" | "jugadores" | "asientos" | "yo">,
	netRole: NetRole | null,
): ActivePlayerInfo | null {
	const g = m.general;
	if (!g || m.asientos.length < 2 || g.fin != null) return null;
	const starting = g.mulligan != null || g.turno.numero === 0;
	const id = starting ? g.turno.primero : g.turno.activo;
	const j = m.jugadores[id];
	if (!j) return null;
	const team = j.equipo != null ? g.equipos.find((e) => e.id === j.equipo) : undefined;
	return {
		id,
		nombre: j.nombre,
		color: team?.color || j.color,
		empezando: starting,
		mio: netRole !== null && netRole !== "espectador" && m.yo === id,
	};
}

function useWhoPlays(): ActivePlayerInfo | null {
	const netRole = useNet((s) => s.papel);
	return useTable(useShallow((s) => whoPlays(s, netRole)));
}

/** The phrase: "Your turn", "Ana's turn", "You start", "Ana starts". */
function useTurnText(): (q: ActivePlayerInfo) => string {
	const { t } = useLang();
	return (q) =>
		q.empezando
			? q.mio
				? t("You go first")
				: t("{quien} goes first", { quien: q.nombre })
			: q.mio
				? t("Your turn")
				: t("{quien}'s turn", { quien: q.nombre });
}

/**
 * **Whose turn it is**, in the table bar: in the player's color, and in the app's
 * color when it is yours. `compacto`: the mobile bar, without background except
 * on your turn, so that it fits above the turn number.
 */
export function TurnChip({ compacto: compact = false }: { compacto?: boolean }) {
	const q = useWhoPlays();
	const text = useTurnText();
	if (!q) return null;
	return (
		<span
			className={cn(
				"flex max-w-44 min-w-0 items-center font-semibold whitespace-nowrap",
				compact
					? "gap-1 self-start rounded-sm text-[11px]"
					: "gap-1.5 rounded-md px-1.5 py-0.5 text-xs",
				q.mio ? "bg-primary px-1 text-primary-foreground" : !compact && "bg-white/10",
			)}
		>
			<span
				className={cn(
					"shrink-0 rounded-full ring-1 ring-white/60",
					compact ? "size-2" : "size-2.5",
				)}
				style={{ background: q.color }}
			/>
			<span className="min-w-0 truncate">{text(q)}</span>
		</span>
	);
}

/**
 * **The turn changes**: the phrase large for a moment, in the middle of the
 * table. It receives no pointer (it is not in the way if a card is being
 * played); it does not show on opening the table or on undo, only when the turn
 * advances.
 */
export function TurnNotice() {
	const turnNumber = useTable((s) => s.general?.turno.numero ?? 0);
	const q = useWhoPlays();
	const text = useTurnText();
	const seen = useRef(turnNumber);
	const [notice, setNotice] = useState<number | null>(null);
	useEffect(() => {
		const before = seen.current;
		seen.current = turnNumber;
		if (turnNumber <= before) {
			setNotice(null);
			return;
		}
		setNotice(turnNumber);
		const id = window.setTimeout(() => setNotice(null), TURN_NOTICE_MS);
		return () => window.clearTimeout(id);
	}, [turnNumber]);
	if (notice === null || !q || q.empezando) return null;
	return (
		<div className="pointer-events-none absolute inset-x-2 top-[18%] z-[7100] flex justify-center">
			<div
				key={notice}
				className="max-w-full animate-[aviso-turno_1.8s_ease-out_forwards] truncate rounded-full border-2 bg-black/80 px-5 py-2 text-base font-semibold sm:text-lg text-white shadow-2xl"
				style={{ borderColor: q.mio ? "var(--primary)" : q.color }}
			>
				{text(q)}
			</div>
		</div>
	);
}

/**
 * **The board ring** of the player whose turn it is, on top of everything on the
 * board and without receiving the pointer. Without blur: it is over moving cards
 * and a large blur would have to be repainted each time.
 */
export function TurnRing() {
	const viewing = useTable(boardOf);
	const q = useWhoPlays();
	if (!q || q.empezando || q.id !== viewing) return null;
	return (
		<div
			className="pointer-events-none absolute inset-0 z-[6600] rounded-md"
			style={{
				boxShadow:
					"inset 0 0 0 3px var(--primary), inset 0 0 0 6px color-mix(in srgb, var(--primary) 30%, transparent)",
			}}
		/>
	);
}
