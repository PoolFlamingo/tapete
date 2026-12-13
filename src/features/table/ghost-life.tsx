import { useMemo, useRef, useState } from "react";
import type { Action } from "@/bindings/Action";
import type { GhostLife as GhostLifeData } from "@/bindings/GhostLife";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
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
import { NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "./actions";
import { commandersOf, safeDelta } from "./commander-damage";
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
	const f = useTable((s) => s.general?.ghost ?? null);
	const others = useTable((s) => s.general?.extraGhosts ?? NONE);
	const show = useUi((s) => s.table.ghost);
	// On mobile it goes a bit lower (top right is "Pass turn") and is smaller.
	const mobile = useMobileTable();
	if (!f?.visible || !show) return null;
	const top = mobile ? 52 : 56;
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
function StatTracker({
	f,
	other,
	others,
}: {
	f: GhostLifeData;
	other: number | null;
	others: number;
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
	const compact = mobile && others > 0;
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
	const out =
		f.life <= 0 || poison >= poisonLimit || commanders.some(([, n]) => n >= commanderLimit);
	const attacked = arrows.filter(
		(x) =>
			x.kind === "attack" &&
			(other === null ? x.to.type === "ghost" : x.to.type === "otherGhost" && x.to.id === other),
	).length;
	return (
		<GhostMenu f={f} other={other} others={others}>
			<div
				{...{ [GHOST_ATTRIBUTE]: other === null ? "" : String(other) }}
				className={cn(
					"pointer-events-auto flex items-center gap-1 rounded-full border border-white/15 bg-black/60 text-white shadow-lg backdrop-blur-md",
					compact ? "min-h-8 px-2 py-0.5" : mobile ? "px-1.5 py-0" : "px-2 py-1",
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
				onClick={compact ? () => useScreen.getState().setLayer("life") : undefined}
				onWheel={(e) => add(e.deltaY < 0 ? 1 : -1)}
				data-tutorial={other === null ? "table-ghost" : undefined}
			>
				<Icon icon="game-icons:ghost" className="size-4 opacity-80" />
				{compact ? (
					<span className="sr-only">{ghostName(t, other, others)}</span>
				) : (
					<span className="text-[10px] opacity-70">{ghostName(t, other, others)}</span>
				)}
				{compact && (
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

function GhostMenu({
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
