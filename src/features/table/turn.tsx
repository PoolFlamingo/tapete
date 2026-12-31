import { useEffect, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { NetRole } from "@/bindings/NetRole";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, type Table, useTable } from "@/stores/table-store";
import { STEP_NAMES } from "./event-texts";
import { isAttackWaiting } from "./ghosts/attack";
import * as op from "./operations";
import { canMoveStep, currentStep, nextStep, STEPS } from "./steps";

/** How long the "turn of…" notice in the center lasts, in ms (the same as its animation). */
const TURN_NOTICE_MS = 1800;

/** Who is being waited on: whoever has the turn or, before the first, whoever will start. */
export type ActivePlayerInfo = {
	id: number;
	name: string;
	color: string;
	/** The first turn has not started yet. */
	starting: boolean;
	mine: boolean;
};

/**
 * Who is playing, or `null` if there is nothing to point out: in solitaire it is
 * always one, and with the game over it is nobody's. "Mine" only exists over the
 * network: in a local game, "me" is the player being viewed, and in any case the
 * name is said.
 */
export function whoPlays(
	m: Pick<Table, "general" | "players" | "seats" | "me">,
	netRole: NetRole | null,
): ActivePlayerInfo | null {
	const g = m.general;
	if (!g || m.seats.length < 2 || g.end != null) return null;
	const starting = g.mulligan != null || g.turn.number === 0;
	const id = starting ? g.turn.first : g.turn.active;
	const j = m.players[id];
	if (!j) return null;
	const team = j.team != null ? g.teams.find((e) => e.id === j.team) : undefined;
	return {
		id,
		name: j.name,
		color: team?.color || j.color,
		starting: starting,
		mine: netRole !== null && netRole !== "spectator" && m.me === id,
	};
}

function useWhoPlays(): ActivePlayerInfo | null {
	const netRole = useNet((s) => s.role);
	return useTable(useShallow((s) => whoPlays(s, netRole)));
}

/** The phrase: "Your turn", "Ana's turn", "You start", "Ana starts". */
function useTurnText(): (q: ActivePlayerInfo) => string {
	const { t } = useLang();
	return (q) =>
		q.starting
			? q.mine
				? t("You go first")
				: t("{who} goes first", { who: q.name })
			: q.mine
				? t("Your turn")
				: t("{who}'s turn", { who: q.name });
}

/**
 * **Whose turn it is**, in the table bar: in the player's color, and in the app's
 * color when it is yours. `compact`: the mobile bar, without background except
 * on your turn, so that it fits above the turn number.
 */
export function TurnChip({ compact = false }: { compact?: boolean }) {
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
				q.mine ? "bg-primary px-1 text-primary-foreground" : !compact && "bg-white/10",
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
	const turnNumber = useTable((s) => s.general?.turn.number ?? 0);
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
	if (notice === null || !q || q.starting) return null;
	return (
		<div className="pointer-events-none absolute inset-x-2 top-[18%] z-[7100] flex justify-center">
			<div
				key={notice}
				className="max-w-full animate-[turn-notice_1.8s_ease-out_forwards] truncate rounded-full border-2 bg-black/80 px-5 py-2 text-base font-semibold sm:text-lg text-white shadow-2xl"
				style={{ borderColor: q.mine ? "var(--primary)" : q.color }}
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
	if (!q || q.starting || q.id !== viewing) return null;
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

/** «They attack you»: the ghosts have attacked and the turn waits for the answer (`Turn.ghosts`). */
export function AttackChip({ compact = false }: { compact?: boolean }) {
	const { t } = useLang();
	const waiting = useTable((s) => isAttackWaiting(s.general));
	if (!waiting) return null;
	return (
		<span
			className={cn(
				"flex min-w-0 items-center gap-1 bg-rose-600 font-semibold whitespace-nowrap text-white",
				compact ? "self-start rounded-sm px-1 text-[10px]" : "rounded-md px-1.5 py-0.5 text-xs",
			)}
		>
			<Icon icon="game-icons:crossed-swords" className={compact ? "size-3" : "size-3.5"} />
			<span className="min-w-0 truncate">{t("The ghosts attack")}</span>
		</span>
	);
}

/**
 * **The phases strip** (only in games created with «Phases»): the five steps of the turn, the
 * current one marked. Whoever has the turn moves it by tapping a step; the others only see it.
 * `compact` (phone): a single chip with the step and five dots, which advances to the next one.
 */
export function StepStrip({ compact = false }: { compact?: boolean }) {
	const { t } = useLang();
	const step = useTable((s) => currentStep(s));
	const mine = useTable((s) => canMoveStep(s));
	const attack = useTable((s) => isAttackWaiting(s.general));
	// While the ghosts attack, `AttackChip` takes its place: the turn is already over.
	if (step === null || attack) return null;
	if (compact) {
		const next = nextStep(step);
		return (
			<button
				type="button"
				disabled={!mine || next === null}
				onClick={() => next && void op.setStep(next)}
				aria-label={t("Phase: {step}", { step: t(STEP_NAMES[step]) })}
				className={cn(
					"flex min-w-0 items-center gap-1 self-start rounded-sm px-1 text-[10px] font-medium",
					mine ? "bg-white/10" : "text-white/70",
				)}
			>
				<span className="flex shrink-0 gap-0.5">
					{STEPS.map((s) => (
						<span
							key={s}
							className={cn("size-1.5 rounded-full", s === step ? "bg-primary" : "bg-white/25")}
						/>
					))}
				</span>
				<span className="min-w-0 truncate">{t(STEP_NAMES[step])}</span>
			</button>
		);
	}
	return (
		<div
			className="flex items-center gap-0.5 rounded-md bg-white/10 p-0.5"
			data-tutorial="step-strip"
		>
			{STEPS.map((s) => (
				<button
					key={s}
					type="button"
					disabled={!mine}
					onClick={() => void op.setStep(s)}
					className={cn(
						"rounded-sm px-1.5 py-0.5 text-[11px] font-medium whitespace-nowrap",
						s === step ? "bg-primary text-primary-foreground" : "text-white/70",
						mine && s !== step && "hover:bg-white/10",
					)}
				>
					{t(STEP_NAMES[s])}
				</button>
			))}
		</div>
	);
}
