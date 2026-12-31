import { useMemo, useRef, useState } from "react";
import type { Action } from "@/bindings/Action";
import type { GhostBoard } from "@/bindings/GhostBoard";
import type { GhostLife as GhostLifeData } from "@/bindings/GhostLife";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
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
import { countIn, NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform, zoneOf } from "./actions";
import { attackersOfGhost } from "./arrow-logic";
import { commandersOf, safeDelta } from "./commander-damage";
import { isGhostOut } from "./ghosts/attack";
import { endpointOf } from "./ghosts/logic";
import { HoldStepButton } from "./hold-step";
import { LifeDelta } from "./life-delta";
import { ghostName } from "./mobile/life-logic";
import { PLUS_MINUS_MOBILE, PLUS_MINUS_TOUCH } from "./player-life";
import { askNumber, useScreen } from "./screen";
import { useMobileTable } from "./table-format";
import { chooseGhost } from "./targeting";

/** How long to wait for the life clicks to stop before sending them together, in ms. */
const BATCH_MS = 700;

/** Attribute of the ghost's counter: the arrows aimed at it arrive there (`arrows.tsx`). */
export const GHOST_ATTRIBUTE = "data-ghost-life";

/** How many imagined opponents there can be (`MAX_GHOSTS` of `table_engine::model`). */
const MAX_GHOSTS = 9;

/**
 * **The imagined opponents of solitaire**, one below another and each with its
 * life; if they do not fit, another column continues on the left. They are only
 * counters: the sparring does not look at them, so having more brings no more
 * reactions.
 */
export function GhostLifePanel() {
	const { t } = useLang();
	const f = useTable((s) => s.general?.ghost ?? null);
	const others = useTable((s) => s.general?.extraGhosts ?? NONE);
	const show = useUi((s) => s.table.ghost);
	// On mobile it goes a bit lower (top right is "Pass turn") and is smaller.
	const mobile = useMobileTable();
	// With battlefields of their own they are here when their side is folded, whatever that setting says.
	const fights = f?.board != null;
	if (!f?.visible || !(show || fights)) return null;
	const top = mobile ? 52 : 56;
	const theirs = fights ? others.length + 1 : 0;
	return (
		<div
			// With `wrap-reverse` the cross axis is reversed: `items-start` sticks them to the right.
			className="pointer-events-none absolute flex flex-col flex-wrap-reverse content-start items-start gap-1"
			style={{
				right: mobile ? 8 : 12,
				top: top,
				zIndex: 5500,
				// Without reaching my life counter, at the bottom right.
				maxHeight: `calc(100% - ${top + BOTTOM_HEIGHT}px)`,
			}}
		>
			{theirs > 0 && (
				<Button
					size="xs"
					variant="secondary"
					className="pointer-events-auto rounded-full shadow-lg"
					onClick={() => useUi.getState().setTableSettings({ ghostsFolded: false })}
				>
					<Icon icon="lucide:chevron-down" />
					{t("See their side")}
				</Button>
			)}
			<StatTracker f={f} other={null} others={others.length} />
			{others.map((x, i) => (
				// They are identified by their place: when one is removed, those behind take over its place.
				<StatTracker key={i} f={x} other={i} others={others.length} />
			))}
		</div>
	);
}

/** What they leave free at the bottom: my life, the zones and the hand. */
const BOTTOM_HEIGHT = 165;

/**
 * An imagined opponent's life, like another player's: − and + (or the wheel) are
 * batched into a single event, and its menu has damage, gain life, poison and
 * commander damage. With an arrow in progress, clicking it makes it the target.
 * It turns red when it would be out (life, poison or a commander); who wins is
 * decided by the person.
 */
export function StatTracker({
	f,
	other,
	others,
	inSide = false,
	narrow = false,
}: {
	f: GhostLifeData;
	other: number | null;
	others: number;
	/** On the ghosts' side (`ghosts/ghost-side.tsx`), which already is the target of the arrows. */
	inSide?: boolean;
	/** Without − and +: the wheel, the menu or, on a phone, the life screen. */
	narrow?: boolean;
}) {
	const { t } = useLang();
	const isTargeting = useScreen((s) => s.mode?.kind === "arrow");
	const poisonLimit = useTable((s) => s.options?.poisonLimit ?? 10);
	const commanderLimit = useTable((s) => s.options?.commanderDamageLimit ?? 21);
	const arrows = useTable((s) => s.general?.arrows ?? NONE);
	const cards = useTable((s) => s.cards);
	const names = useMemo(
		() => Object.fromEntries(commandersOf(cards).map((c) => [c.id, c.name])),
		[cards],
	);
	const mobile = useMobileTable();
	// On mobile, with several, a small chip: otherwise they would cover the battlefield. Tapping
	// it opens the life screen, where each one is with its counts (and holding it, its menu).
	const compact = narrow || (mobile && others > 0);
	const [pending, setPending] = useState(0);
	const timer = useRef<number | null>(null);
	const accumulated = useRef(0);

	const add = (d: number) => {
		accumulated.current += d;
		setPending(accumulated.current);
		if (timer.current) window.clearTimeout(timer.current);
		timer.current = window.setTimeout(() => {
			const n = accumulated.current;
			accumulated.current = 0;
			timer.current = null;
			setPending(0);
			if (n !== 0) void perform(lifeAction(other, n));
		}, BATCH_MS);
	};

	const poison = f.poison ?? 0;
	const commanders = Object.entries(f.commanderDamage).filter(([, n]) => n > 0);
	const out = isGhostOut(f, { poisonLimit, commanderDamageLimit: commanderLimit });
	const attacked = attackersOfGhost(arrows, cards, other);
	return (
		<GhostMenu f={f} other={other} others={others}>
			<div
				{...(inSide
					? {}
					: {
							[GHOST_ATTRIBUTE]: other === null ? "" : String(other),
							// Dropping my creatures here attacks this ghost (`targeting.ts::attackGhostAt`).
							"data-attack-ghost": other === null ? "" : String(other),
						})}
				className={cn(
					"pointer-events-auto flex shrink-0 items-center gap-1 rounded-full border border-white/15 bg-black/60 text-white shadow-lg",
					!inSide && "backdrop-blur-md",
					inSide
						? "h-7 px-2 py-0"
						: compact
							? "min-h-8 px-2 py-0.5"
							: mobile
								? "px-1.5 py-0"
								: "px-2 py-1",
					isTargeting && "cursor-crosshair ring-2 ring-primary",
					!isTargeting && out && "ring-2 ring-rose-500",
				)}
				// With an arrow in progress, the click is to aim at it (not for − or +).
				onClickCapture={(e) => {
					if (chooseGhost(t, other)) {
						e.preventDefault();
						e.stopPropagation();
					}
				}}
				onClick={compact && mobile ? () => useScreen.getState().setLayer("life") : undefined}
				onWheel={(e) => add(e.deltaY < 0 ? 1 : -1)}
				data-tutorial={other === null ? "table-ghost" : undefined}
			>
				<Icon icon="game-icons:ghost" className="size-4 opacity-80" />
				{compact ? (
					<span className="sr-only">{ghostName(t, other, others)}</span>
				) : (
					<span className="text-[10px] opacity-70">{ghostName(t, other, others)}</span>
				)}
				{compact && others > 0 && (
					<span aria-hidden="true" className="text-[10px] opacity-70 tabular-nums">
						{other === null ? 1 : other + 2}
					</span>
				)}
				{!compact && (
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
				<div
					className={cn("relative flex flex-col items-center leading-none", !compact && "min-w-9")}
				>
					<span className="text-lg font-bold tabular-nums">{f.life + pending}</span>
					<LifeDelta incoming={null} pending={pending} />
				</div>
				{!compact && (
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
				{poison > 0 && (
					<TapHelp help={t("Poison")}>
						<span
							className={cn(
								"ml-0.5 flex items-center gap-0.5 text-xs tabular-nums",
								poison >= poisonLimit && "text-rose-400",
							)}
						>
							<Icon icon="game-icons:poison-bottle" className="size-3.5" />
							{poison}
						</span>
					</TapHelp>
				)}
				{commanders.map(([id, n]) => (
					<TapHelp key={id} help={t("Damage from {name}", { name: names[Number(id)] ?? "" })}>
						<span
							className={cn(
								"ml-0.5 flex items-center gap-0.5 text-xs tabular-nums",
								n >= commanderLimit && "text-rose-400",
							)}
						>
							<Icon icon="game-icons:crowned-skull" className="size-3.5" />
							{n}
						</span>
					</TapHelp>
				))}
				{attacked > 0 && (
					<TapHelp help={t("Attackers")}>
						<span className="ml-0.5 flex items-center gap-0.5 text-xs text-rose-300 tabular-nums">
							<Icon icon="game-icons:crossed-swords" className="size-3.5" />
							{attacked}
						</span>
					</TapHelp>
				)}
			</div>
		</GhostMenu>
	);
}

/** The actions for adding to a ghost: the first and the others go through different variants. */
function lifeAction(other: number | null, delta: number): Action {
	return other === null
		? { type: "ghostLife", delta }
		: { type: "otherGhostLife", ghost: other, delta };
}

function poisonAction(other: number | null, delta: number): Action {
	return other === null
		? { type: "ghostPoison", delta }
		: { type: "otherGhostPoison", ghost: other, delta };
}

/** Of a ghost that fights: its lands and rocks by hand, and where its dead creatures are. */
function FightingItems({ other, board }: { other: number | null; board: GhostBoard }) {
	const { t } = useLang();
	const graveyard = useTable((s) => countIn(s, zoneOf(board.seat, "graveyard")));
	const exile = useTable((s) => countIn(s, zoneOf(board.seat, "exile")));
	const mana = (lands: number, rocks: number) =>
		perform({ type: "ghostMana", ghost: endpointOf(other), lands, rocks });
	const see = (zone: "graveyard" | "exile") =>
		useScreen.getState().open({ kind: "zone", player: board.seat, zone });
	return (
		<>
			<ContextMenuSeparator />
			{/* What the text of a spell gives it (Afterlife, Generous Gift, Beast Within…). */}
			<ContextMenuItem
				onSelect={() => useScreen.getState().open({ kind: "tokens", to: board.seat })}
			>
				<Icon icon="lucide:square-stack" />
				{t("Create token…")}
			</ContextMenuItem>
			<ContextMenuSub>
				<ContextMenuSubTrigger>
					<Icon icon="game-icons:forest" />
					{t("Its lands and mana rocks")}
				</ContextMenuSubTrigger>
				<ContextMenuSubContent className="text-xs">
					<ContextMenuItem onSelect={() => mana(1, 0)}>
						<Icon icon="lucide:plus" />
						{t("One more land")}
					</ContextMenuItem>
					<ContextMenuItem disabled={board.lands === 0} onSelect={() => mana(-1, 0)}>
						<Icon icon="lucide:minus" />
						{t("One less land")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => mana(0, 1)}>
						<Icon icon="lucide:plus" />
						{t("One more mana rock")}
					</ContextMenuItem>
					<ContextMenuItem disabled={board.rocks === 0} onSelect={() => mana(0, -1)}>
						<Icon icon="lucide:minus" />
						{t("One less mana rock")}
					</ContextMenuItem>
				</ContextMenuSubContent>
			</ContextMenuSub>
			<ContextMenuItem disabled={graveyard === 0} onSelect={() => see("graveyard")}>
				<Icon icon="game-icons:tombstone" />
				{t("See its graveyard ({n})##ghost", { n: graveyard })}
			</ContextMenuItem>
			<ContextMenuItem disabled={exile === 0} onSelect={() => see("exile")}>
				<Icon icon="game-icons:portal" />
				{t("See its exile ({n})##ghost", { n: exile })}
			</ContextMenuItem>
		</>
	);
}

export function GhostMenu({
	f,
	other,
	others,
	children,
}: {
	f: GhostLifeData;
	other: number | null;
	others: number;
	children: React.ReactNode;
}) {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	const commanders = useMemo(() => commandersOf(cards), [cards]);
	const poison = f.poison ?? 0;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<ContextMenuItem
					onSelect={() =>
						askNumber(t("Damage"), 1, (n) => perform(lifeAction(other, -Math.abs(n))))
					}
				>
					<Icon icon="game-icons:flame" />
					{t("Damage…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						askNumber(t("Lifegain"), 1, (n) => perform(lifeAction(other, Math.abs(n))))
					}
				>
					<Icon icon="game-icons:hearts" />
					{t("Gain life…")}
				</ContextMenuItem>
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => perform(poisonAction(other, 1))}>
					<Icon icon="game-icons:poison-bottle" />
					{t("One more poison")}
				</ContextMenuItem>
				<ContextMenuItem disabled={poison === 0} onSelect={() => perform(poisonAction(other, -1))}>
					<Icon icon="game-icons:poison-bottle" />
					{t("One less poison")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						askNumber(t("Poison counters (negative: remove)"), 1, (n) => {
							const delta = safeDelta(poison, n);
							if (delta !== 0) void perform(poisonAction(other, delta));
						})
					}
				>
					<Icon icon="game-icons:poison-bottle" />
					{t("Poison…")}
				</ContextMenuItem>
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
										askNumber(t("Damage from {name}", { name: c.name }), 1, (n) => {
											const delta = safeDelta(f.commanderDamage[c.id] ?? 0, n);
											return perform(
												other === null
													? { type: "ghostCommanderDamage", commander: c.id, delta }
													: {
															type: "otherGhostCommanderDamage",
															ghost: other,
															commander: c.id,
															delta,
														},
											);
										})
									}
								>
									{c.name} · {f.commanderDamage[c.id] ?? 0}
								</ContextMenuItem>
							))}
						</ContextMenuSubContent>
					</ContextMenuSub>
				)}
				{f.board && <FightingItems other={other} board={f.board} />}
				<ContextMenuSeparator />
				<ContextMenuItem
					disabled={others + 1 >= MAX_GHOSTS}
					onSelect={() => perform({ type: "addGhost" })}
				>
					<Icon icon="game-icons:ghost" />
					{t("Add another ghost")}
				</ContextMenuItem>
				{other !== null && (
					<ContextMenuItem onSelect={() => perform({ type: "removeGhost", ghost: other })}>
						<Icon icon="lucide:x" />
						{t("Remove this ghost")}
					</ContextMenuItem>
				)}
			</ContextualContent>
		</ContextMenu>
	);
}
