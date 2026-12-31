import { useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Dialog, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { boardOf, NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform, stoppedByPause } from "../actions";
import { commandersOf } from "../commander-damage";
import { LifeDelta, LifeDeltaOf, useLifeDelta } from "../life-delta";
import { LifeHistorySheet } from "../life-history-view";
import { PlayerMarks } from "../player-marks";
import { useScreen } from "../screen";
import {
	type Accumulator,
	actionFor,
	countedTarget,
	countedTargets,
	createAccumulator,
	createHoldRepeater,
	ghostName,
	type HoldRepeater,
	keyFor,
	type LifeTarget,
	LONG_STEP,
	lifeOf,
	type StatKind,
	sameTarget,
	TAP_STEP,
	toggleTarget,
} from "./life-logic";

type LifeTab = "life" | "poison" | "commander";

/**
 * **The mobile life screen** (table plan, B5.10 and inventory §22): life, poison
 * and commander damage full screen. − and + add one at a time with a tap and ten
 * at a time when held; several players can be chosen at once (and the solitaire
 * ghost) and the change goes to all of them. It sends the same `Action` as the
 * board counters (`life-logic.ts`); who is out is still decided by the engine
 * and confirmed by the person.
 */
export function LifeScreen() {
	const isOpen = useScreen((s) => s.layer === "life");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useScreen.getState().setLayer(null)}>
			{isOpen && <LifeContent />}
		</Dialog>
	);
}

function LifeContent() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.seats));
	const players = useTable((s) => s.players);
	const ghost = useTable((s) => s.general?.ghost ?? null);
	const others = useTable((s) => s.general?.extraGhosts ?? NONE);
	const showGhost = useUi((s) => s.table.ghost) || ghost?.board != null;
	const teams = useTable((s) => s.general?.teams);
	const cards = useTable((s) => s.cards);
	const viewing = useTable(boardOf);
	const commanders = useMemo(() => commandersOf(cards), [cards]);
	const hasGhost = ghost?.visible === true && showGhost;
	const [selected, setSelected] = useState<LifeTarget[]>([{ kind: "player", id: viewing }]);
	const [tab, setTab] = useState<LifeTab>("life");
	const [history, setHistory] = useState(false);
	const [commander, setCommander] = useState<number | null>(null);
	const [, repaint] = useState(0);
	const tallyRef = useRef<StatKind>({ what: "life" });
	const targets = useRef(new Map<string, { o: LifeTarget; c: StatKind }>());
	const currentCommander = commander ?? commanders[0]?.id ?? null;
	const tally: StatKind =
		tab === "commander" && currentCommander !== null
			? { what: "commander", commander: currentCommander }
			: { what: tab === "poison" ? "poison" : "life" };
	tallyRef.current = tally;

	// What a target already has in a count (for commander damage, which does not go below 0).
	const valueFor = (o: LifeTarget, c: StatKind): number => {
		if (o.kind === "ghost" || o.kind === "otherGhost") {
			const f = o.kind === "ghost" ? ghost : others[o.i];
			if (!f) return 0;
			if (c.what === "life") return f.life;
			if (c.what === "poison") return f.poison ?? 0;
			return f.commanderDamage[c.commander] ?? 0;
		}
		const j = players[o.id];
		if (!j) return 0;
		if (c.what === "life") return lifeOf(j, teams);
		if (c.what === "poison") return j.poison;
		return j.commanderDamage[c.commander] ?? 0;
	};
	const valueRef = useRef(valueFor);
	valueRef.current = valueFor;

	const accumulator = useRef<Accumulator | null>(null);
	if (accumulator.current === null) {
		accumulator.current = createAccumulator(
			(key, n) => {
				const x = targets.current.get(key);
				if (!x) return;
				const action = actionFor(x.o, x.c, n, valueRef.current(x.o, x.c));
				if (action) void perform(action);
			},
			() => repaint((v) => v + 1),
		);
	}
	// On closing, whatever was tapped and not sent gets sent.
	useEffect(() => () => accumulator.current?.empty(), []);

	const apply = (delta: number) => {
		if (stoppedByPause()) return;
		// With shared life, a team is a single target even if both are chosen.
		const c = tallyRef.current;
		for (const o of countedTargets(selected, c, players, teams)) {
			const key = keyFor(o, c);
			targets.current.set(key, { o, c });
			accumulator.current?.add(key, delta);
		}
	};
	const pendingFor = (o: LifeTarget) =>
		accumulator.current?.pending(keyFor(countedTarget(o, tally, players, teams), tally)) ?? 0;

	const solo = selected.length === 1 ? selected[0] : undefined;
	const soloIncoming = useLifeDelta(solo?.kind === "player" ? solo.id : null);
	const nameOf = (o: LifeTarget) =>
		o.kind === "ghost"
			? ghostName(t, null, others.length)
			: o.kind === "otherGhost"
				? ghostName(t, o.i, others.length)
				: (players[o.id]?.name ?? "");
	const title = tab === "life" ? t("Life") : tab === "poison" ? t("Poison") : t("Commander damage");

	return (
		<AdaptiveDialog
			className="flex flex-col gap-2.5 sm:max-w-3xl"
			unsavedChanges={false}
			data-tutorial="table-life-screen"
		>
			<DialogTitle className="sr-only">{title}</DialogTitle>
			<DialogDescription className="sr-only">
				{t("Tap to add or subtract one at a time; hold to do it ten at a time.")}
			</DialogDescription>
			<div className="flex shrink-0 items-center gap-1.5 pr-10" role="tablist">
				{(
					[
						["life", t("Life")],
						["poison", t("Poison")],
						["commander", t("Commander##card")],
					] as const
				).map(([id, text]) => (
					<button
						key={id}
						type="button"
						role="tab"
						aria-selected={tab === id}
						disabled={id === "commander" && commanders.length === 0}
						onClick={() => setTab(id)}
						className={cn(
							"min-h-11 flex-1 rounded-lg border px-2 text-sm font-medium disabled:opacity-40",
							tab === id ? "border-primary bg-primary text-primary-foreground" : "bg-muted/40",
						)}
					>
						{text}
					</button>
				))}
				<button
					type="button"
					aria-label={t("Life history")}
					onClick={() => setHistory(true)}
					className="flex min-h-11 min-w-11 items-center justify-center rounded-lg border bg-muted/40"
				>
					<Icon icon="lucide:history" className="size-4" />
				</button>
			</div>
			<LifeHistorySheet open={history} onClose={() => setHistory(false)} seats={seats} />
			{tab === "commander" && commanders.length > 0 && (
				<ScrollArea className="shrink-0" viewportClassName="max-w-full">
					<div className="flex gap-1.5 p-1">
						{commanders.map((c) => (
							<button
								key={c.id}
								type="button"
								aria-pressed={currentCommander === c.id}
								onClick={() => setCommander(c.id)}
								className={cn(
									"flex min-h-11 shrink-0 items-center gap-1.5 rounded-lg border px-2.5 text-xs",
									currentCommander === c.id ? "border-primary bg-primary/15" : "bg-muted/40",
								)}
							>
								<Icon icon="game-icons:crown" className="size-4" />
								{c.name}
							</button>
						))}
					</div>
				</ScrollArea>
			)}
			<div className="flex min-h-0 flex-1 gap-2.5">
				<ScrollArea className="w-52 shrink-0" viewportClassName="h-full">
					<div className="flex flex-col gap-1 p-1">
						<p className="px-1 text-[11px] text-muted-foreground">
							{t("Choose who; you can choose several.")}
						</p>
						{seats.map((id) => {
							const j = players[id];
							if (!j) return null;
							const o: LifeTarget = { kind: "player", id };
							const sel = selected.some((x) => sameTarget(x, o));
							const p = pendingFor(o);
							return (
								<button
									key={id}
									type="button"
									aria-pressed={sel}
									onClick={() => setSelected((e) => toggleTarget(e, o))}
									className={cn(
										"flex min-h-11 items-center gap-2 rounded-lg border px-2 py-1 text-left text-xs",
										sel ? "border-primary bg-primary/15" : "bg-muted/40",
										j.eliminated && "opacity-50",
									)}
								>
									<span className="size-3 shrink-0 rounded-full" style={{ background: j.color }} />
									<span className="flex min-w-0 flex-1 flex-col leading-tight">
										<span className="truncate font-medium">{j.name}</span>
										<PlayerMarks player={id} small />
									</span>
									<StatValue
										value={valueFor(o, tally)}
										pending={p}
										player={tab === "life" ? id : undefined}
									/>
								</button>
							);
						})}
						{hasGhost &&
							[null, ...others.map((_, i) => i)].map((other) => {
								const o: LifeTarget =
									other === null ? { kind: "ghost" } : { kind: "otherGhost", i: other };
								const chosen = selected.some((x) => sameTarget(x, o));
								return (
									<button
										key={other ?? "first"}
										type="button"
										aria-pressed={chosen}
										onClick={() => setSelected((e) => toggleTarget(e, o))}
										className={cn(
											"flex min-h-11 items-center gap-2 rounded-lg border px-2 py-1 text-left text-xs",
											chosen ? "border-primary bg-primary/15" : "bg-muted/40",
										)}
									>
										<Icon icon="game-icons:ghost" className="size-4 shrink-0 opacity-80" />
										<span className="min-w-0 flex-1 truncate font-medium">{nameOf(o)}</span>
										<StatValue value={valueFor(o, tally)} pending={pendingFor(o)} />
									</button>
								);
							})}
					</div>
				</ScrollArea>
				<div className="flex min-w-0 flex-1 items-center justify-center gap-4">
					<AddButton sign={-1} onAdd={apply} />
					<div className="flex min-w-24 flex-col items-center text-center leading-tight">
						{solo ? (
							<>
								<span className="max-w-40 truncate text-xs text-muted-foreground">
									{nameOf(solo)}
								</span>
								<span className="relative">
									<span className="text-6xl font-bold tabular-nums">
										{valueFor(solo, tally) + pendingFor(solo)}
									</span>
									<LifeDelta
										incoming={tab === "life" ? soloIncoming : null}
										pending={pendingFor(solo)}
										className="-top-3 text-xs"
									/>
								</span>
							</>
						) : (
							<>
								<span className="text-xs text-muted-foreground">
									{t("{n} players chosen", { n: selected.length })}
								</span>
								<Icon icon="lucide:users" className="size-10 text-muted-foreground" />
							</>
						)}
					</div>
					<AddButton sign={1} onAdd={apply} />
				</div>
			</div>
		</AdaptiveDialog>
	);
}

/** A player's number in the list, with what is still unsent. */
function StatValue({
	value,
	pending,
	player,
}: {
	value: number;
	pending: number;
	/** Whose life it is, to show what reaches them from the table (only on the life tab). */
	player?: number;
}) {
	return (
		<span className="relative flex flex-col items-end leading-none tabular-nums">
			{player !== undefined && <LifeDeltaOf player={player} className="-top-4 right-0 left-auto" />}
			<b className="text-base">{value + pending}</b>
			{pending !== 0 && (
				<span className="text-[10px] text-muted-foreground">
					{pending > 0 ? "+" : "−"}
					{Math.abs(pending)}
				</span>
			)}
		</span>
	);
}

/**
 * A − or + button: a tap adds 1, held adds 10 and repeats while still pressed.
 * The click arriving on release does nothing more (it all goes through the
 * pointer events, which are not lost even if the finger leaves the button).
 */
function AddButton({ sign, onAdd }: { sign: 1 | -1; onAdd: (delta: number) => void }) {
	const { t } = useLang();
	const last = useRef(onAdd);
	last.current = onAdd;
	const holder = useRef<HoldRepeater | null>(null);
	if (holder.current === null) {
		holder.current = createHoldRepeater(() => last.current(sign * LONG_STEP));
	}
	useEffect(() => () => holder.current?.cancel(), []);
	return (
		<button
			type="button"
			aria-label={sign > 0 ? t("Add##sum") : t("Subtract")}
			onPointerDown={(e) => {
				e.currentTarget.setPointerCapture(e.pointerId);
				holder.current?.download();
			}}
			onPointerUp={() => {
				if (holder.current?.upload()) last.current(sign * TAP_STEP);
			}}
			onPointerCancel={() => holder.current?.cancel()}
			// touch: holding the finger does not open the system menu (adding ten at a time goes through the pointer).
			onContextMenu={(e) => e.preventDefault()}
			className="flex size-24 shrink-0 touch-none items-center justify-center rounded-full border-2 bg-muted/40 text-5xl leading-none font-light select-none active:bg-primary/20"
		>
			{sign > 0 ? "+" : "−"}
		</button>
	);
}
