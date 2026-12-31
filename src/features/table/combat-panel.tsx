import { type CSSProperties, useEffect, useMemo, useRef, useState } from "react";
import type { AttackerView } from "@/bindings/AttackerView";
import type { CardId } from "@/bindings/CardId";
import type { CombatWarning } from "@/bindings/CombatWarning";
import type { Endpoint } from "@/bindings/Endpoint";
import type { Fight } from "@/bindings/Fight";
import type { GhostBlock } from "@/bindings/GhostBlock";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { NONE, useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { buryDead, useCombatLeft } from "./combat-deaths";
import {
	corrected,
	deathsOf,
	fightSignature,
	fightsFor,
	isAttacking,
	myDeaths,
	receivedBy,
} from "./combat-logic";
import { ATTACK_REASONS, BLOCK_PROBLEMS, BLOCK_REASONS, traitName } from "./combat-names";
import { groupsOf, isAttackWaiting, reasonOf, startsFolded } from "./ghosts/attack";
import {
	ATTACKER_ROWS,
	AttackersMenu,
	ClashLine,
	GhostGroup,
	MyTurnButton,
} from "./ghosts/attack-panel";
import { askToBlock, useCanAskToBlock } from "./ghosts/ghost-side";
import { endpointOf, FIRST_GHOST_SEAT, lastAnswer, seatName, seatOfEndpoint } from "./ghosts/logic";
import { HoldStepButton } from "./hold-step";
import { OfferNotice } from "./linked/offers";
import { ReleasedPrompt } from "./linked/table-effects";
import { ghostName } from "./mobile/life-logic";
import { useScreen } from "./screen";
import { useMobileTable } from "./table-format";
import { chooseCard } from "./targeting";

type Translate = (text: string, vars?: Record<string, string | number>) => string;

/**
 * **The combat panel** (the combat assistance; `table_engine::combat`). Only in games created
 * with it (`variants.combat`): without it there is nothing here and each player counts their
 * life by hand (Pablo, 2026-12-13).
 *
 * The account is the engine's (`general.combat`): the screen paints it. Whoever confirms a
 * combat (the defender; against a ghost or one's own battle, the attacker) sees each attacker
 * with its blockers and warnings, blocks from here («Block with…», one board at a time on the
 * phone), may correct the totals and confirms with one tap (`resolveCombat`, one event and one
 * undo). The others involved see the same in read only. The creatures that would die are not
 * moved: their controller sends them to the graveyard with one tap (`DeathsPrompt`).
 */
export function CombatPanel() {
	const { t } = useLang();
	const enabled = useTable((s) => s.variants?.combat === true);
	const fights = useTable((s) => s.general?.combat?.fights ?? NONE);
	const deaths = useTable((s) => s.general?.combatDeaths ?? NONE);
	const cards = useTable((s) => s.cards);
	const me = useTable((s) => s.me);
	const mobile = useMobileTable();
	const [sheet, setSheet] = useState(false);
	// The ghosts have attacked and the turn waits: it opens by itself, and «Respond» puts it aside
	// (like the arrow of its header in any combat, to see what is under it).
	const attacked = useTable((s) => isAttackWaiting(s.general));
	const [aside, setAside] = useState(false);
	// A local game on one device: whoever holds it confirms every combat.
	const offline = useNet((s) => s.role === null);
	const severalSeats = useTable((s) => s.seats.length > 1);
	const local = offline && severalSeats;
	// The creatures of the ghosts that fight have nobody else to send them to the graveyard.
	const ghosts = useTable((s) => s.variants?.ghosts != null);
	const anyone = local || ghosts;
	const mine = useMemo(() => myDeaths(deaths, cards, me, anyone), [deaths, cards, me, anyone]);
	const { confirm, watch } = useMemo(
		() => fightsFor(fights, me, cards, local),
		[fights, me, cards, local],
	);

	const all = [...confirm, ...watch];
	useEffect(() => {
		if (all.length > 0) return;
		setSheet(false);
		setAside(false);
	}, [all.length]);
	// «Block with…» asks to tap my creatures: on the phone the sheet must get out of the way.
	const choosingBlockers = useScreen((s) => s.mode?.kind === "block");
	// And it is over as soon as that creature no longer attacks (confirmed, undone, exiled…): left on,
	// the next attack would not open this panel.
	const blocked = useScreen((s) => (s.mode?.kind === "block" ? s.mode.attacker : null));
	useEffect(() => {
		if (blocked !== null && !isAttacking(fights, blocked)) useScreen.getState().setMode(null);
	}, [blocked, fights]);
	const comes = attacked && confirm.length > 0;
	useEffect(() => {
		if (choosingBlockers) return setSheet(false);
		if (comes) {
			setSheet(true);
			setAside(false);
		}
	}, [choosingBlockers, comes]);
	const respond = attacked
		? () => {
				setSheet(false);
				setAside(true);
			}
		: undefined;
	const coming = confirm.reduce(
		(n, f) => n + (f.defender.type === "player" ? receivedBy(f.outcome, f.defender).life : 0),
		0,
	);
	// Sideways on a phone the seat bar reaches the bottom: the chip goes to its right.
	const { horizontal } = useFormFactor();
	// And after the ghosts' side, whose creatures it would cover.
	const ghostSideEnd = useScreen((s) => s.ghostSideEnd);
	// Over the hand, whatever it measures, and under the ghosts' side: neither the panel nor «My
	// turn» cover the cards of either.
	const room = useScreen((s) => s.boardRoom);
	const place = {
		...(ghostSideEnd && {
			left: ghostSideEnd + 8,
			maxWidth: `calc(100% - ${ghostSideEnd + 20}px)`,
		}),
		bottom: room.hand + (mobile ? 22 : 8),
	};
	// Without the combat assistance there are no fights, but here also wait what the linked effects
	// leave to decide: the deaths (the one that gave the +1/+1 is gone), what can come back from
	// exile and what a card offers when it enters.
	const fighting = enabled && all.length > 0;
	const cardsOf = all.map((f, i) => (
		<FightCard
			key={sideKey(f.defender)}
			fight={f}
			canConfirm={confirm.includes(f)}
			onRespond={respond}
			onFold={mobile || i > 0 ? undefined : () => setAside(true)}
		/>
	));
	return (
		<div
			className={cn(
				"pointer-events-none absolute z-[7000] flex max-w-[calc(100%-1.5rem)] flex-col items-start gap-1.5",
				mobile && horizontal ? "left-32" : "left-3",
			)}
			style={place}
		>
			<OfferNotice />
			<ReleasedPrompt />
			{fighting &&
				(mobile || aside ? (
					<>
						<button
							type="button"
							onClick={() => (mobile ? setSheet(true) : setAside(false))}
							className={cn(
								"pointer-events-auto flex items-center gap-1.5 rounded-full border bg-card px-3 py-1.5 text-xs font-semibold shadow-lg",
								confirm.length > 0 && "border-rose-500/70",
							)}
						>
							<Icon icon="game-icons:crossed-swords" className="size-4 text-rose-400" />
							{attacked
								? coming > 0
									? t("They attack you: {n} damage", { n: coming })
									: t("They attack you")
								: confirm.length > 0
									? t("Combat: confirm")
									: t("Combat")}
						</button>
						{mobile && (
							<MenuSheet isOpen={sheet} onClose={() => setSheet(false)} title={t("Combat")}>
								<div className="flex flex-col gap-2.5">{cardsOf}</div>
							</MenuSheet>
						)}
					</>
				) : (
					<ScrollArea
						className="pointer-events-auto w-[26rem] max-w-full rounded-xl"
						viewportClassName="max-h-[min(55vh,var(--panel-room))]"
						style={{ "--panel-room": `${Math.max(160, room.field - 16)}px` } as CSSProperties}
					>
						<div className="flex flex-col gap-1.5 p-1">{cardsOf}</div>
					</ScrollArea>
				))}
			{mine.length > 0 && <DeathsPrompt ids={mine} fighting={fighting} />}
			{attacked && confirm.length === 0 && <MyTurnButton />}
		</div>
	);
}

const sideKey = (e: Endpoint) => `${e.type}-${"id" in e ? e.id : 0}`;

/** Who a combat is against, in words. */
function defenderName(e: Endpoint, t: Translate): string {
	const m = useTable.getState();
	if (e.type === "player") return m.players[e.id]?.name ?? "?";
	const others = m.general?.extraGhosts.length ?? 0;
	if (e.type === "ghost") return ghostName(t, null, others);
	if (e.type === "otherGhost") return ghostName(t, e.id, others);
	return m.cards[e.id]?.origin?.name ?? t("a battle");
}

function cardName(id: CardId, t: Translate): string {
	return useTable.getState().cards[id]?.origin?.name ?? t("a card");
}

/** A warning in words, or `null` if it is not about this attacker (or about none). */
function warningText(w: CombatWarning, t: Translate, attacker: CardId | null): string | null {
	const about = (id: CardId) => (attacker === null ? null : id === attacker);
	switch (w.type) {
		case "illegalBlock":
			return about(w.attacker)
				? t("{blocker} probably can't block it: {reason}", {
						blocker: cardName(w.blocker, t),
						reason: t(BLOCK_PROBLEMS[w.reason]),
					})
				: null;
		case "menace":
			return about(w.attacker) ? t("It has menace: it needs two or more blockers.") : null;
		case "oneAtMost":
			return about(w.attacker) ? t("It can't be blocked by more than one creature.") : null;
		case "mustBeBlocked":
			return about(w.attacker) ? t("Every creature able to block it should block it.") : null;
		case "attackerHasDefender":
			return about(w.card) ? t("It has defender: it can't attack.") : null;
		case "duplicateAttack":
			return about(w.card) ? t("It points at two things: only the first counts.") : null;
		case "pileBlocked":
			return about(w.attacker)
				? t("Only one of the pile is blocked. To block more, take them out of the pile.")
				: null;
		case "annihilator":
			return about(w.attacker)
				? t("Annihilator: the defender sacrifices {n} permanents.", { n: w.amount })
				: null;
		case "notADefender":
			return attacker === null
				? t("{blocker} doesn't defend in this combat: its block is ignored.", {
						blocker: cardName(w.blocker, t),
					})
				: null;
		case "cantBeAttacked":
			return attacker === null ? t("Creatures can't attack this player.") : null;
		case "attackTax":
			return attacker === null
				? t("Attacking this player costs {n}: the attacker pays it by hand.", { n: w.amount })
				: null;
		case "noDefenseCounters":
			return attacker === null
				? t("{card} has no loyalty or defense counters: put them by hand.", {
						card: cardName(w.card, t),
					})
				: null;
	}
}

function FightCard({
	fight,
	canConfirm,
	onRespond,
	onFold,
}: {
	fight: Fight;
	canConfirm: boolean;
	/** The ghosts' attack, which waits for the answer: puts the panel aside to play with the table. */
	onRespond?: () => void;
	/** On a computer, leaves the panel in one line. */
	onFold?: () => void;
}) {
	const { t } = useLang();
	const me = useTable((s) => s.me);
	const cards = useTable((s) => s.cards);
	const signature = fightSignature(fight);
	const proposed = receivedBy(fight.outcome, fight.defender);
	const [edit, setEdit] = useState<{ life: number; poison: number } | null>(null);
	// Other attackers or blockers: the corrections start again.
	useEffect(() => {
		setEdit(null);
	}, [signature]);
	const totals = edit ?? { life: proposed.life, poison: proposed.poison };
	const toPlayer = fight.defender.type !== "card";
	const defendsIt = fight.defender.type === "player" && fight.defender.id === me;
	const confirm = () => {
		const outcome = edit ? corrected(fight.outcome, fight.defender, edit) : fight.outcome;
		void perform({ type: "resolveCombat", against: fight.defender, outcome });
	};
	const general = fight.warnings
		.map((w) => warningText(w, t, null))
		.filter((x): x is string => x !== null);
	// Against a ghost that fights: whether it blocks is asked before confirming, and it says why.
	const defender = fight.defender;
	const other = defender.type === "otherGhost" ? defender.id : null;
	const seat = useTable((s) => seatOfEndpoint(s.general, defender));
	const ask = useCanAskToBlock(other, seat) && canConfirm;
	const log = useTable((s) => s.log);
	const answer = useMemo(
		() => (seat === null ? null : lastAnswer(log, endpointOf(other))),
		[log, seat, other],
	);
	const row = (a: AttackerView) => (
		<AttackerRow
			key={a.card}
			a={a}
			fight={fight}
			answer={answer}
			canBlock={canConfirm && toPlayer}
		/>
	);
	const groups = onRespond ? groupsOf(fight.attackers, cards) : [];
	const folded = startsFolded(groups);
	const dies = fight.outcome.dies;
	// What reaches the planeswalkers and battles, which is not the player's life.
	const toCards = fight.outcome.counters.flatMap(([id, kind, n]): [CardId, number][] =>
		n < 0 && /^(loyalty|defense)$/i.test(kind) ? [[id, -n]] : [],
	);
	const gains = fight.outcome.gains.filter(([, n]) => n > 0);
	return (
		<section
			className={cn(
				"flex flex-col gap-2 rounded-xl border bg-card p-2.5 text-xs shadow-lg",
				canConfirm && "border-rose-500/60",
			)}
		>
			<header className="flex items-center gap-2">
				<Icon icon="game-icons:crossed-swords" className="size-4 shrink-0 text-rose-400" />
				<span className="min-w-0 flex-1 truncate font-semibold">
					{defendsIt
						? t("They attack you")
						: t("Combat against {name}", { name: defenderName(fight.defender, t) })}
				</span>
				{!canConfirm && (
					<span className="shrink-0 text-[10px] text-muted-foreground">
						{t("Waiting for {name}", {
							name: useTable.getState().players[fight.confirmer]?.name ?? "?",
						})}
					</span>
				)}
				{onFold && (
					<WithTooltip content={t("Collapse {panel}", { panel: t("Combat") })}>
						<Button
							size="icon"
							variant="ghost"
							className="-my-1 size-6 shrink-0"
							aria-label={t("Collapse {panel}", { panel: t("Combat") })}
							onClick={onFold}
						>
							<Icon icon="lucide:chevron-down" className="size-3.5" />
						</Button>
					</WithTooltip>
				)}
			</header>
			<ul className={groups.length > 1 ? "flex flex-col gap-1.5" : ATTACKER_ROWS}>
				{groups.length > 1
					? groups.map((g) => (
							<GhostGroup key={g.seat} group={g} folded={folded}>
								{g.attackers.map(row)}
							</GhostGroup>
						))
					: fight.attackers.map(row)}
			</ul>
			{onRespond && <ClashLine />}
			{answer?.length === 0 && (
				<p className="text-[11px] text-muted-foreground">{t("The ghost doesn't block.")}</p>
			)}
			{general.map((n) => (
				<p
					key={n}
					className="flex items-start gap-1 text-[11px] text-amber-600 dark:text-amber-300"
				>
					<Icon icon="lucide:triangle-alert" className="mt-0.5 size-3 shrink-0" />
					{n}
				</p>
			))}
			{toPlayer && (
				<div className="flex flex-wrap items-center gap-x-3 gap-y-1">
					<Total
						label={t("Life lost")}
						value={totals.life}
						editable={canConfirm}
						onChange={(life) => setEdit({ ...totals, life })}
					/>
					<Total
						label={t("Poison")}
						value={totals.poison}
						editable={canConfirm}
						onChange={(poison) => setEdit({ ...totals, poison })}
					/>
					{proposed.fromCommanders > 0 && (
						<span className="text-[10px] text-muted-foreground">
							{t("{n} from commanders", { n: proposed.fromCommanders })}
						</span>
					)}
				</div>
			)}
			{toCards.length > 0 && (
				<p className="text-[11px]">
					{toCards
						.map(([id, n]) => t("{name}: {n} damage", { name: cardName(id, t), n }))
						.join(" · ")}
				</p>
			)}
			{gains.length > 0 && (
				<p className="text-[11px] text-emerald-600 dark:text-emerald-300">
					{gains
						.map(([j, n]) =>
							t("{name} gains {n} life", {
								name: seatName(useTable.getState(), j, t),
								n: n,
							}),
						)
						.join(" · ")}
				</p>
			)}
			{dies.length > 0 && (
				<p className="flex items-start gap-1 text-[11px]">
					<Icon icon="game-icons:tombstone" className="mt-0.5 size-3 shrink-0" />
					{t("Would die: {names}", { names: dies.map((id) => cardName(id, t)).join(", ") })}
				</p>
			)}
			{/* Always in view: with many attackers, or a phone sideways, the list scrolls behind it. */}
			<footer className="sticky bottom-0 -mx-2.5 -mb-2.5 flex flex-wrap justify-end gap-1.5 rounded-b-xl bg-card p-2.5 pt-1.5">
				{onRespond && canConfirm && (
					<>
						<AttackersMenu fight={fight} />
						<Button size="sm" variant="outline" onClick={onRespond}>
							<Icon icon="lucide:hand" />
							{t("Respond")}
						</Button>
					</>
				)}
				{canConfirm ? (
					<>
						{ask && (
							<Button size="sm" onClick={() => askToBlock(other)}>
								<Icon icon="game-icons:shield" />
								{t("Does it block?")}
							</Button>
						)}
						<Button size="sm" variant={ask ? "outline" : "default"} onClick={confirm}>
							<Icon icon="lucide:check" />
							{t("Confirm combat")}
						</Button>
					</>
				) : (
					fight.attackers.some((a) => cards[a.card]?.controller === me) && (
						<Button
							size="sm"
							variant="outline"
							onClick={() => void perform({ type: "removeArrows", from: null })}
						>
							{t("End combat")}
						</Button>
					)
				)}
			</footer>
		</section>
	);
}

/** An attacker of a combat: its figures, why it attacks, who blocks it and what is wrong with that. */
function AttackerRow({
	a,
	fight,
	answer,
	canBlock,
}: {
	a: AttackerView;
	fight: Fight;
	/** How the ghost said it blocks, if it was asked. */
	answer: GhostBlock[] | null;
	canBlock: boolean;
}) {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	const mode = useScreen((s) => s.mode);
	const reason = useTable((s) => reasonOf(s.general, a));
	const blocks =
		answer?.filter((b) => b.attacker === a.card && a.blockers.includes(b.blocker)) ?? [];
	const notes = fight.warnings
		.map((w) => warningText(w, t, a.card))
		.filter((x): x is string => x !== null);
	// A creature of mine chosen to block with an arrow («Block…», or «Attack / target»
	// from a creature that is not the attacker's): tapping the row picks this attacker.
	const choosingBlocker =
		mode?.kind === "arrow" &&
		(mode.arrow === "block" ||
			(mode.arrow === "attack" && cards[mode.source]?.controller !== cards[a.card]?.controller));
	const extras = a.traits.map((x) => traitName(x, t)).filter((x): x is string => x !== null);
	return (
		<li
			key={a.card}
			data-block-attacker={a.card}
			className={cn(
				"flex flex-col gap-1 rounded-lg border p-1.5",
				choosingBlocker && "cursor-crosshair ring-2 ring-primary",
			)}
		>
			<button
				type="button"
				className="flex min-w-0 items-center gap-1.5 text-left"
				// With «Block…» chosen in a creature's menu, tapping the row picks this attacker.
				onClick={() => {
					const c = cards[a.card];
					if (choosingBlocker && c) chooseCard(c, t);
				}}
			>
				<span className="min-w-0 flex-1 truncate font-medium">
					{cardName(a.card, t)}
					{a.count > 1 && ` ×${a.count}`}
				</span>
				{a.target.type === "card" && (
					<span className="shrink-0 truncate text-[10px] text-muted-foreground">
						→ {cardName(a.target.id, t)}
					</span>
				)}
				<span className="shrink-0 font-semibold tabular-nums">
					{a.byToughness ? t("{n} (by toughness)", { n: a.damage }) : `${a.power}/${a.toughness}`}
				</span>
			</button>
			{extras.length > 0 && (
				<span className="text-[10px] text-muted-foreground">{extras.join(" · ")}</span>
			)}
			{reason && (
				<span className="text-[10px] text-muted-foreground">{t(ATTACK_REASONS[reason])}</span>
			)}
			<div className="flex flex-wrap items-center gap-1">
				{a.blockers.map((b) => (
					<Blocker key={b} blocker={b} attacker={a.card} />
				))}
				{canBlock && (
					<Button
						size="xs"
						variant="outline"
						onClick={() => useScreen.getState().setMode({ kind: "block", attacker: a.card })}
					>
						<Icon icon="game-icons:shield" />
						{t("Block with…")}
					</Button>
				)}
			</div>
			{/* The same reason, once: those that kill it together. */}
			{[...new Set(blocks.map((b) => b.why))].map((why) => (
				<span key={why} className="text-[10px] text-muted-foreground">
					{blocks
						.filter((b) => b.why === why)
						.map((b) => cardName(b.blocker, t))
						.join(", ")}
					: {t(BLOCK_REASONS[why])}
				</span>
			))}
			{notes.map((n) => (
				<p
					key={n}
					className="flex items-start gap-1 text-[11px] text-amber-600 dark:text-amber-300"
				>
					<Icon icon="lucide:triangle-alert" className="mt-0.5 size-3 shrink-0" />
					{n}
				</p>
			))}
		</li>
	);
}

/** A blocker's chip; mine carries an X that removes my block. */
function Blocker({ blocker, attacker }: { blocker: CardId; attacker: CardId }) {
	const { t } = useLang();
	const me = useTable((s) => s.me);
	const offline = useNet((s) => s.role === null);
	// In a local game on one device, any block is removed from here.
	const mine = useTable(
		(s) =>
			s.cards[blocker]?.controller === me ||
			(s.cards[blocker]?.controller ?? 0) >= FIRST_GHOST_SEAT ||
			(offline && s.seats.length > 1),
	);
	return (
		<span className="flex max-w-40 items-center gap-1 rounded-full border bg-muted/40 py-0.5 pr-0.5 pl-2 text-[11px]">
			<Icon icon="game-icons:shield" className="size-3 shrink-0" />
			<span className="truncate">{cardName(blocker, t)}</span>
			{mine && (
				<WithTooltip content={t("Stop blocking")}>
					<button
						type="button"
						aria-label={t("Stop blocking")}
						className="flex size-5 shrink-0 items-center justify-center rounded-full hover:bg-accent"
						onClick={() =>
							void perform({
								type: "removeArrow",
								from: { type: "card", id: blocker },
								to: { type: "card", id: attacker },
								kind: "block",
							})
						}
					>
						<Icon icon="lucide:x" className="size-3" />
					</button>
				</WithTooltip>
			)}
		</span>
	);
}

/** A total of the combat; the confirmer corrects it with − / + (held, ten at a time). */
function Total({
	label,
	value,
	editable,
	onChange,
}: {
	label: string;
	value: number;
	editable: boolean;
	onChange: (v: number) => void;
}) {
	const { t } = useLang();
	return (
		<span className="flex items-center gap-1">
			<span className="text-muted-foreground">{label}</span>
			{editable && (
				<HoldStepButton
					sign={-1}
					label={t("Less")}
					disabled={value <= 0}
					onStep={(d) => onChange(Math.max(0, value + d))}
					className="flex size-6 items-center justify-center rounded-md border hover:bg-accent disabled:opacity-30"
				>
					−
				</HoldStepButton>
			)}
			<b className="min-w-5 text-center tabular-nums">{value}</b>
			{editable && (
				<HoldStepButton
					sign={1}
					label={t("More")}
					onStep={(d) => onChange(value + d)}
					className="flex size-6 items-center justify-center rounded-md border hover:bg-accent"
				>
					+
				</HoldStepButton>
			)}
		</span>
	);
}

/**
 * **What would die**: of what the last confirmed combat says would die, what I control and is
 * still on the battlefield. One tap sends it to the graveyard; or I dismiss it (regenerate,
 * indestructible put late…). The engine forgets it when the turn passes.
 */
function DeathsPrompt({ ids, fighting }: { ids: CardId[]; fighting: boolean }) {
	const { t } = useLang();
	const key = ids.join(",");
	const dismissed = useCombatLeft((s) => s.dismissed);
	const setDismissed = (dismissed: string | null) => useCombatLeft.setState({ dismissed });
	const cards = useTable((s) => s.cards);
	// Another combat in the same turn may kill another one of the same pile: it is asked again.
	const wasFighting = useRef(fighting);
	useEffect(() => {
		if (wasFighting.current && !fighting) useCombatLeft.setState({ dismissed: null });
		wasFighting.current = fighting;
	}, [fighting]);
	if (dismissed === key) return null;
	const { fromPile } = deathsOf(ids, cards);
	return (
		<div className="pointer-events-auto flex max-w-full flex-wrap items-center gap-2 rounded-xl border bg-card px-2.5 py-1.5 text-xs shadow-lg">
			<Icon icon="game-icons:tombstone" className="size-4 shrink-0" />
			<span className="min-w-0 flex-1">
				{t("Would die: {names}", {
					names: ids
						.map((id) => `${cardName(id, t)}${fromPile.includes(id) ? " ×1" : ""}`)
						.join(", "),
				})}
			</span>
			<Button size="sm" onClick={() => void buryDead(ids)}>
				{t("To the graveyard")}
			</Button>
			<Button size="sm" variant="ghost" onClick={() => setDismissed(key)}>
				{t("Dismiss")}
			</Button>
		</div>
	);
}
