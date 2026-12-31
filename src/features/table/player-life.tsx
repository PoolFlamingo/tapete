import { useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { PlayerId } from "@/bindings/PlayerId";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useOriginals } from "@/stores/originals-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform, stoppedByPause } from "./actions";
import { PLAYER_COUNTERS } from "./colors";
import { safeDelta } from "./commander-damage";
import { isAttackWaiting } from "./ghosts/attack";
import { HoldStepButton } from "./hold-step";
import { LifeDelta, lifeTone, useLifeDelta } from "./life-delta";
import { LifeHistory } from "./life-history-view";
import * as op from "./operations";
import { toggleOriginals } from "./originals";
import { PlayerMarks } from "./player-marks";
import { askNumber, useScreen } from "./screen";
import { useMobileTable } from "./table-format";
import { ControlTurnItems } from "./turn-control";
import { controlledTurn, turnTakenFromMe } from "./turn-control-logic";

/** The life "−" and "+" with a finger (44 px) and on mobile (~39 px: two 44 px
 * counters ate into the battlefield of a phone held sideways). */
export const PLUS_MINUS_TOUCH = "[[data-touch]_&]:min-h-11 [[data-touch]_&]:min-w-11";
export const PLUS_MINUS_MOBILE = "min-h-9 min-w-9";

/** How long to wait for the life clicks to stop before sending them together, in ms. */
const BATCH_MS = 700;

/**
 * **A player's life** (`capturas/pablo/05`): clicking − and + (or the wheel)
 * adds; consecutive clicks are batched into a single event and the sum is shown
 * ("40 + 2 = 42"). With its menu: damage, poison, commander, counters,
 * designations, reveal the hand and concede. Beside it, the pass turn button and
 * the chosen counters.
 *
 * `foreign`: another player's, over their board when viewing them (over the
 * network); without the pass turn button or what only oneself does (drain,
 * reveal the hand, end). `withName`: with their name in front, so that it is
 * known whose it is.
 */
export function PlayerLife({
	player,
	foreign: isOthers = false,
	withName = false,
}: {
	player: PlayerId;
	foreign?: boolean;
	withName?: boolean;
}) {
	const { t } = useLang();
	const j = useTable((s) => s.players[player]);
	const active = useTable((s) => s.general?.turn.active === player);
	// Whoever controls this player's turn (Mindslaver, Emrakul) passes it for them.
	const controlling = useTable((s) => controlledTurn(s) === player);
	// And whoever's turn is controlled by someone else online does not pass it.
	const taken = useTable(turnTakenFromMe);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const attackWaiting = useTable((s) => isAttackWaiting(s.general));
	const team = useTable((s) =>
		j?.team != null ? s.general?.teams.find((e) => e.id === j.team) : undefined,
	);
	const trackers = useUi((s) => s.table.trackers);
	// On mobile, "Pass turn" is the round button at the top (`mobile/controls.tsx`).
	const mobile = useMobileTable();
	// Whoever is only watching sees life and counters, without −/+ or menu: they cannot change them.
	const viewOnly = useNet((s) => s.role === "spectator");
	const incoming = useLifeDelta(player);
	const [pending, setPending] = useState(0);
	const timer = useRef<number | null>(null);
	const accumulated = useRef(0);
	if (!j) return null;
	const life = team?.sharedLife ?? j.life;

	const add = (d: number) => {
		if (stoppedByPause()) return;
		accumulated.current += d;
		setPending(accumulated.current);
		if (timer.current) window.clearTimeout(timer.current);
		timer.current = window.setTimeout(() => {
			const n = accumulated.current;
			accumulated.current = 0;
			timer.current = null;
			setPending(0);
			if (n !== 0) void perform({ type: "life", player: player, delta: n });
		}, BATCH_MS);
	};

	const visibleItems = PLAYER_COUNTERS.filter(
		(c) => trackers.includes(c.kind) || (j.counters[c.kind] ?? 0) !== 0,
	);
	const numberView = (
		<div
			className={cn(
				"relative flex flex-col items-center leading-none",
				mobile ? "min-w-9" : "min-w-12 cursor-pointer",
			)}
			// On mobile, tapping the number opens the life screen (with poison and commander); elsewhere,
			// the history of how it got there.
			onClick={() => mobile && useScreen.getState().setLayer("life")}
		>
			<span
				className={cn(
					"font-bold tabular-nums transition-colors duration-300",
					mobile ? "text-xl" : "text-2xl",
					lifeTone(pending !== 0 ? pending : incoming?.delta),
				)}
			>
				{life + pending}
			</span>
			<LifeDelta incoming={incoming} pending={pending} />
		</div>
	);
	return (
		<div
			className="flex flex-col items-end gap-1.5"
			data-tutorial={isOthers ? undefined : "table-life"}
		>
			<PlayerMarks player={player} />
			{visibleItems.length > 0 && (
				<div className="flex flex-wrap justify-end gap-1">
					{visibleItems.map((c) => (
						<span
							key={c.kind}
							className="flex items-center gap-1 rounded-full bg-black/60 px-1.5 py-0.5 text-[10px] text-white"
						>
							{t(c.name)}
							{!viewOnly && (
								<button
									type="button"
									className={cn("px-0.5", mobile ? PLUS_MINUS_MOBILE : PLUS_MINUS_TOUCH)}
									onClick={() =>
										void perform({
											type: "playerCounter",
											player: player,
											kind: c.kind,
											delta: -1,
										})
									}
								>
									−
								</button>
							)}
							<b className="tabular-nums">{j.counters[c.kind] ?? 0}</b>
							{!viewOnly && (
								<button
									type="button"
									className={cn("px-0.5", mobile ? PLUS_MINUS_MOBILE : PLUS_MINUS_TOUCH)}
									onClick={() =>
										void perform({
											type: "playerCounter",
											player: player,
											kind: c.kind,
											delta: 1,
										})
									}
								>
									+
								</button>
							)}
						</span>
					))}
				</div>
			)}
			<div className="flex items-center gap-2">
				{withName && (
					<span
						className="max-w-32 truncate rounded-full px-2 py-0.5 text-[11px] font-medium text-white shadow"
						style={{ background: team?.color || j.color }}
					>
						{j.name}
					</span>
				)}
				{active && !mulligan && (!isOthers || controlling) && !(taken && !isOthers) && !mobile && (
					<Button
						size="sm"
						onClick={() => void op.passTurn()}
						className="rounded-full shadow-lg"
						data-tutorial="table-pass"
					>
						{attackWaiting ? t("My turn") : t("Pass turn")}
					</Button>
				)}
				<PlayerMenu player={player} foreign={isOthers}>
					<div
						// The arrows attacking me point there (`arrows.tsx`).
						data-life-of={player}
						className={cn(
							"flex items-center gap-1 rounded-full border border-white/15 bg-black/60 text-white shadow-lg backdrop-blur-md",
							mobile ? "px-1 py-0" : "px-2 py-1",
							life <= 0 && "ring-2 ring-rose-500",
						)}
						onWheel={(e) => !viewOnly && add(e.deltaY < 0 ? 1 : -1)}
					>
						{!viewOnly && (
							<HoldStepButton
								sign={-1}
								onStep={add}
								label={t("Subtract")}
								className={cn(
									"px-1.5 text-lg leading-none",
									mobile ? PLUS_MINUS_MOBILE : PLUS_MINUS_TOUCH,
								)}
							>
								−
							</HoldStepButton>
						)}
						{mobile ? numberView : <LifeHistory player={player}>{numberView}</LifeHistory>}
						{!viewOnly && (
							<HoldStepButton
								sign={1}
								onStep={add}
								label={t("Add##sum")}
								className={cn(
									"px-1.5 text-lg leading-none",
									mobile ? PLUS_MINUS_MOBILE : PLUS_MINUS_TOUCH,
								)}
							>
								+
							</HoldStepButton>
						)}
					</div>
				</PlayerMenu>
			</div>
		</div>
	);
}

function PlayerMenu({
	player,
	foreign: isOthers,
	children,
}: {
	player: PlayerId;
	foreign: boolean;
	children: React.ReactNode;
}) {
	const exists = useTable((s) => s.players[player] !== undefined);
	if (!exists) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<PlayerMenuItems player={player} foreign={isOthers} />
			</ContextualContent>
		</ContextMenu>
	);
}

/**
 * **Everything in a player's menu**: life, commander damage, counters, designations and the control
 * of their turn. Their life counter and their miniature (`mini-board.tsx`) show the same one, so
 * nothing is missing depending on where it is opened; `foreign` leaves out what only oneself does
 * (drain, reveal the hand, end the game). Whoever only watches just chooses the language of the
 * cards.
 */
export function PlayerMenuItems({
	player,
	foreign: isOthers,
}: {
	player: PlayerId;
	foreign: boolean;
}) {
	const { t } = useLang();
	const j = useTable((s) => s.players[player]);
	const designations = useTable((s) => s.general?.designations);
	const commanders = useTable(
		useShallow((s) => Object.values(s.cards).filter((c) => c.origin?.info.isCommander)),
	);
	const trackers = useUi((s) => s.table.trackers);
	const originals = useOriginals((s) => s.modes[player] === true);
	// Ending everyone's game is up to the host (as in the bar).
	const canManage = useNet((s) => s.role === null || s.role === "host");
	const viewOnly = useNet((s) => s.role === "spectator");
	const replaying = useReplay((s) => s.isActive !== null);
	if (!j) return null;
	const originalsItem = (
		<ContextMenuItem onSelect={() => toggleOriginals(player)}>
			<Icon icon="lucide:languages" />
			{originals ? "✓ " : ""}
			{t("Original cards in my language")}
		</ContextMenuItem>
	);
	if (viewOnly || replaying) return originalsItem;
	const toggleTracker = (kind: string) =>
		useUi.getState().setTableSettings({
			trackers: trackers.includes(kind) ? trackers.filter((x) => x !== kind) : [...trackers, kind],
		});
	return (
		<>
			<LifeOptions player={player}>
				{!isOthers && (
					<>
						<ContextMenuItem
							onSelect={() =>
								askNumber(t("Drain (each opponent loses, you gain)"), 1, (n) =>
									perform({ type: "drain", n: Math.abs(n) }),
								)
							}
						>
							<Icon icon="game-icons:flame" />
							{t("Drain…")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() =>
								askNumber(t("Life to everyone (negative: damage)"), -1, (n) =>
									perform({ type: "lifeToAll", delta: n, opponentsOnly: false }),
								)
							}
						>
							<Icon icon="game-icons:hearts" />
							{t("Life to everyone…")}
						</ContextMenuItem>
					</>
				)}
			</LifeOptions>
			{commanders.length > 0 && (
				<ContextMenuSub>
					<ContextMenuSubTrigger>
						<Icon icon="game-icons:crown" />
						{t("Commander damage")}
					</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						{commanders.map((c) => (
							<ContextMenuItem
								key={c.id}
								onSelect={() =>
									askNumber(t("Damage from {name}", { name: c.origin?.name ?? "" }), 1, (n) =>
										perform({
											type: "commanderDamage",
											player: player,
											commander: c.id,
											delta: safeDelta(j.commanderDamage[c.id] ?? 0, n),
										}),
									)
								}
							>
								{c.origin?.name} · {j.commanderDamage[c.id] ?? 0}
							</ContextMenuItem>
						))}
						<ContextMenuSeparator />
						<ContextMenuItem
							onSelect={() => useScreen.getState().open({ kind: "commanderDamage" })}
						>
							{t("Commander damage table…")}
						</ContextMenuItem>
					</ContextMenuSubContent>
				</ContextMenuSub>
			)}
			<ContextMenuSub>
				<ContextMenuSubTrigger>
					<Icon icon="lucide:hash" />
					{t("Counters")}
				</ContextMenuSubTrigger>
				<ContextMenuSubContent className="w-52 text-xs">
					{PLAYER_COUNTERS.map((c) => (
						<ContextMenuItem key={c.kind} onSelect={() => toggleTracker(c.kind)}>
							{trackers.includes(c.kind) ? "✓ " : ""}
							{t(c.name)}
						</ContextMenuItem>
					))}
				</ContextMenuSubContent>
			</ContextMenuSub>
			<ContextMenuSeparator />
			<ContextMenuItem
				onSelect={() =>
					perform({
						type: "designate",
						kind: "monarch",
						to: designations?.monarch === player ? null : player,
					})
				}
			>
				<Icon icon="game-icons:crown" />
				{designations?.monarch === player ? t("Stop being the monarch") : t("Become the monarch")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() =>
					perform({
						type: "designate",
						kind: "initiative",
						to: designations?.initiative === player ? null : player,
					})
				}
			>
				<Icon icon="game-icons:dungeon-gate" />
				{designations?.initiative === player ? t("Lose the initiative") : t("Take the initiative")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => perform({ type: "designate", kind: "blessing", to: player })}
			>
				<Icon icon="game-icons:castle" />
				{designations?.blessing.includes(player)
					? t("Remove the city's blessing")
					: t("City's blessing")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() =>
					perform({
						type: "dayNight",
						value: designations?.dayNight === "day" ? "night" : "day",
					})
				}
			>
				{designations?.dayNight === "day" ? (
					<Icon icon="game-icons:moon" />
				) : (
					<Icon icon="game-icons:sun" />
				)}
				{designations?.dayNight === "day" ? t("Make it night") : t("Make it day")}
			</ContextMenuItem>
			<ControlTurnItems player={player} />
			<ContextMenuSeparator />
			{!isOthers && (
				<ContextMenuItem onSelect={() => perform({ type: "revealHand", value: !j.handRevealed })}>
					{j.handRevealed ? <Icon icon="lucide:eye-off" /> : <Icon icon="lucide:eye" />}
					{j.handRevealed ? t("Hide hand") : t("Reveal hand")}
				</ContextMenuItem>
			)}
			{originalsItem}
			{!isOthers && canManage && (
				<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "finish" })}>
					<Icon icon="game-icons:checkered-flag" />
					{t("End the game…")}
				</ContextMenuItem>
			)}
		</>
	);
}

/**
 * A player's life actions in a context menu: damage, gain life (and whatever is
 * passed in between, `children`) and poison. The damage always goes to whoever is
 * pointed at and not to the viewer.
 */
function LifeOptions({ player, children }: { player: PlayerId; children?: React.ReactNode }) {
	const { t } = useLang();
	const poison = useTable((s) => s.players[player]?.poison ?? 0);
	return (
		<>
			<ContextMenuItem
				onSelect={() =>
					askNumber(t("Damage"), 1, (n) =>
						perform({ type: "life", player: player, delta: -Math.abs(n) }),
					)
				}
			>
				<Icon icon="game-icons:flame" />
				{t("Damage…")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() =>
					askNumber(t("Lifegain"), 1, (n) =>
						perform({ type: "life", player: player, delta: Math.abs(n) }),
					)
				}
			>
				<Icon icon="game-icons:hearts" />
				{t("Gain life…")}
			</ContextMenuItem>
			{children}
			<ContextMenuSeparator />
			<ContextMenuItem onSelect={() => perform({ type: "poison", player: player, delta: 1 })}>
				<Icon icon="game-icons:poison-bottle" />
				{t("One more poison")}
			</ContextMenuItem>
			<ContextMenuItem
				disabled={poison === 0}
				onSelect={() => perform({ type: "poison", player: player, delta: -1 })}
			>
				<Icon icon="game-icons:poison-bottle" />
				{t("One less poison")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() =>
					askNumber(t("Poison counters (negative: remove)"), 1, (n) => {
						const delta = safeDelta(poison, n);
						if (delta !== 0) void perform({ type: "poison", player: player, delta });
					})
				}
			>
				<Icon icon="game-icons:poison-bottle" />
				{t("Poison…")}
			</ContextMenuItem>
			<CombatEffectsItem player={player} />
			<ContextMenuItem onSelect={() => void op.proliferate([], [player])}>
				<Icon icon="lucide:circle-plus" />
				{t("Proliferate")}
			</ContextMenuItem>
		</>
	);
}

/** «Combat effects…» (only with the combat assistance): a Fog, Falter… on this player. */
function CombatEffectsItem({ player }: { player: PlayerId }) {
	const { t } = useLang();
	const combat = useTable((s) => s.variants?.combat === true);
	if (!combat) return null;
	return (
		<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "combatEffects", player })}>
			<Icon icon="game-icons:sword-clash" />
			{t("Combat effects…")}
		</ContextMenuItem>
	);
}
