import { useEffect, useRef } from "react";
import { create } from "zustand";
import { useShallow } from "zustand/react/shallow";
import type { Event } from "@/bindings/Event";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { DAMAGE_SETTLE_MS, lifeLost, PROMPT_MS, shouldAskDamage } from "./death-logic";

type DamagePrompt = { player: PlayerId; damage: number };

/**
 * What is known about who dealt the last damage to each player (only on this
 * screen: it serves to note down who eliminated them) and the open question.
 */
export const useDamageSource = create<{
	last: Record<number, PlayerId>;
	question: DamagePrompt | null;
	note: (player: PlayerId, who: PlayerId) => void;
	ask: (p: DamagePrompt | null) => void;
	clear: () => void;
}>((set) => ({
	last: {},
	question: null,
	note: (player, who) => set((s) => ({ last: { ...s.last, [player]: who }, question: null })),
	ask: (prompt) => set({ question: prompt }),
	clear: () => set({ last: {}, question: null }),
}));

/** Each seat's counted life (the team's if it is shared). */
function livesOf(s: ReturnType<typeof useTable.getState>): number[] {
	return s.seats.map((id) => {
		const j = s.players[id];
		const e = j?.team != null ? s.general?.teams.find((x) => x.id === j.team) : undefined;
		return e?.sharedLife ?? j?.life ?? 0;
	});
}

/** Whether the last thing done at the table was confirming a combat (chat aside). */
function fromCombat(log: readonly Event[]): boolean {
	for (let i = log.length - 1; i >= 0; i--) {
		const c = log[i]?.change;
		if (c?.type !== "action") return false;
		if (c.action.type !== "chat" && c.action.type !== "quickNotice") {
			return c.action.type === "resolveCombat";
		}
	}
	return false;
}

/**
 * **Whose damage was it?** When someone takes a lot of damage at once on someone
 * else's turn, they are asked where it came from, with one click for the turn
 * player. If it is not answered, nothing is noted (as before).
 */
export function DamageSourcePrompt() {
	const { t } = useLang();
	const lives = useTable(useShallow(livesOf));
	const prompt = useDamageSource((s) => s.question);
	const previous = useRef<number[] | null>(null);
	const accumulated = useRef<Record<number, number>>({});
	const timer = useRef<number | null>(null);

	// A new game: the previous one's data is forgotten. Also when restarting or in
	// the next one of a match, which stay on the same table and start with the
	// mulligan.
	const isActive = useTable((s) => s.isActive);
	const inMulligan = useTable((s) => s.general?.mulligan != null);
	useEffect(() => {
		if (!isActive || inMulligan) {
			useDamageSource.getState().clear();
			previous.current = null;
			accumulated.current = {};
		}
	}, [isActive, inMulligan]);

	useEffect(() => {
		const before = previous.current;
		previous.current = lives;
		if (!before || before.length !== lives.length) return;
		let any = false;
		lives.forEach((v, i) => {
			const lost = lifeLost(before[i] ?? v, v);
			if (lost > 0) {
				accumulated.current[i] = (accumulated.current[i] ?? 0) + lost;
				any = true;
			} else if (v > (before[i] ?? v)) {
				// If life is regained, what came before no longer counts.
				accumulated.current[i] = 0;
			}
		});
		if (!any) return;
		if (timer.current !== null) window.clearTimeout(timer.current);
		timer.current = window.setTimeout(() => {
			timer.current = null;
			const m = useTable.getState();
			const total = accumulated.current;
			accumulated.current = {};
			const active = m.general?.turn.active ?? 0;
			// A combat of the combat assistance says where it came from: the attacking player.
			const combat = fromCombat(m.log);
			const living = m.seats.filter((id) => m.players[id]?.eliminated == null);
			const online = useNet.getState().role !== null;
			const me = m.me ?? 0;
			const seen = new Set<number>();
			for (const [i, id] of m.seats.entries()) {
				const damage = total[i] ?? 0;
				const team = m.players[id]?.team;
				// With shared life, one question per team is enough.
				if (team != null) {
					if (seen.has(team)) continue;
					seen.add(team);
				}
				if (combat) {
					if (damage > 0 && id !== active) useDamageSource.getState().note(id, active);
					continue;
				}
				if (
					shouldAskDamage({
						total: damage,
						player: id,
						isActive: active,
						alive: living,
						controlled: !online || id === me,
						finished: m.general?.end != null || m.general?.mulligan != null,
					})
				) {
					useDamageSource.getState().ask({ player: id, damage: damage });
					return;
				}
			}
		}, DAMAGE_SETTLE_MS);
	}, [lives]);

	useEffect(
		() => () => {
			if (timer.current !== null) window.clearTimeout(timer.current);
		},
		[],
	);

	// Unanswered, the question goes away by itself.
	useEffect(() => {
		if (!prompt) return;
		const id = window.setTimeout(() => useDamageSource.getState().ask(null), PROMPT_MS);
		return () => window.clearTimeout(id);
	}, [prompt]);

	const seats = useTable(useShallow((s) => s.seats));
	const players = useTable((s) => s.players);
	const active = useTable((s) => s.general?.turn.active ?? 0);
	if (!prompt) return null;
	const who = players[prompt.player];
	if (!who) return null;
	const candidates = seats
		.filter((id) => id !== prompt.player && players[id]?.eliminated == null)
		.sort((a, b) => Number(b === active) - Number(a === active));
	return (
		<div className="absolute top-14 left-1/2 z-[7500] flex max-w-[90%] -translate-x-1/2 flex-col gap-1.5 rounded-xl border border-white/15 bg-black/85 p-2.5 text-xs text-white shadow-lg backdrop-blur-md">
			<div className="flex items-center gap-2">
				<Icon icon="game-icons:crossed-swords" className="size-3.5 text-amber-400" />
				<span>
					{t("{who} took {damage} damage during someone else's turn. Who dealt it?", {
						who: who.name,
						damage: prompt.damage,
					})}
				</span>
				<button
					type="button"
					aria-label={t("Close")}
					className="ml-auto rounded p-0.5 text-white/60 hover:bg-white/10 [[data-touch]_&]:flex [[data-touch]_&]:size-11 [[data-touch]_&]:items-center [[data-touch]_&]:justify-center"
					onClick={() => useDamageSource.getState().ask(null)}
				>
					<Icon icon="lucide:x" className="size-3.5" />
				</button>
			</div>
			<div className="flex flex-wrap gap-1.5">
				{candidates.map((id) => (
					<Button
						key={id}
						size="sm"
						variant={id === active ? "default" : "secondary"}
						className={cn("gap-1.5", id !== active && "text-foreground")}
						onClick={() => useDamageSource.getState().note(prompt.player, id)}
					>
						<span
							className="size-2 rounded-full"
							style={{ background: players[id]?.color ?? "transparent" }}
						/>
						{players[id]?.name}
					</Button>
				))}
				<Button
					size="sm"
					variant="ghost"
					className="text-white/70"
					onClick={() => useDamageSource.getState().ask(null)}
				>
					{t("Never mind")}
				</Button>
			</div>
		</div>
	);
}
