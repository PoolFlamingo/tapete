import { useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { useReplay } from "@/stores/replay-store";
import { cardsIn, NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform, zoneOf } from "../actions";
import { attackersOfGhost } from "../arrow-logic";
import { ASPECT_RATIO } from "../board-layout";
import { withOthersCards } from "../field-spots";
import { GHOST_ATTRIBUTE, GhostMenu, StatTracker } from "../ghost-life";
import { useScreen } from "../screen";
import { type PressHandler, TableCardView } from "../table-card";
import { useMobileTable } from "../table-format";
import { chooseGhost } from "../targeting";
import { type GhostColumn, type GhostSide, ghostSpots } from "./band";
import { canBlock, endpointOf, fightingGhosts, lastAnswer } from "./logic";

const NO_GHOSTS: { other: number | null; seat: PlayerId }[] = [];

/**
 * The ghosts whose creatures are on the board now: all of them on a computer or a tablet, the
 * watched one on a phone, and none with their side folded.
 */
export function useGhostsOnBoard(): { other: number | null; seat: PlayerId }[] {
	const mobile = useMobileTable();
	const folded = useUi((s) => s.table.ghostsFolded);
	const watched = useScreen((s) => s.watchedGhost);
	const keys = useTable(
		useShallow((s) => fightingGhosts(s.general).map((f) => `${f.other ?? ""}:${f.board.seat}`)),
	);
	return useMemo(() => {
		if (folded || keys.length === 0) return NO_GHOSTS;
		const all = keys.map((k) => {
			const [other, seat] = k.split(":");
			return { other: other === "" ? null : Number(other), seat: Number(seat) };
		});
		if (!mobile) return all;
		const one = all.find((g) => (g.other ?? -1) + 1 === watched) ?? all[0];
		return one ? [one] : NO_GHOSTS;
	}, [folded, keys, mobile, watched]);
}

/** Folds or opens the ghosts' side; the app remembers it. */
export const foldGhosts = (on: boolean) => useUi.getState().setTableSettings({ ghostsFolded: on });

/**
 * **The ghosts' side of the table** (`Variants.ghosts`): each one with its life, its mana and its
 * creatures, which are cards like any other: they can be read, tapped, destroyed, exiled or stolen
 * with the same menu and the same drag. Its geometry, in `band.ts`.
 */
export function GhostSideLayer({
	side,
	onPress,
	onDoubleClick,
}: {
	side: GhostSide;
	onPress: PressHandler;
	onDoubleClick: (c: CardView) => void;
}) {
	return (
		<>
			{side.columns.map((c, i) => (
				<Column key={c.seat} column={c} first={i === 0} />
			))}
			<div className="absolute top-0 left-0 z-[2] size-0">
				{side.columns.map((c) => (
					<Creatures key={c.seat} column={c} onPress={onPress} onDoubleClick={onDoubleClick} />
				))}
			</div>
		</>
	);
}

/** The cards of a ghost, with the auras of mine that are on them. */
function useGhostCards(seat: PlayerId) {
	const ids = useTable((s) => cardsIn(s, zoneOf(seat, "battlefield")));
	const cards = useTable((s) => s.cards);
	return { ids: useMemo(() => withOthersCards(ids, cards), [ids, cards]), cards };
}

function Creatures({
	column,
	onPress,
	onDoubleClick,
}: {
	column: GhostColumn;
	onPress: PressHandler;
	onDoubleClick: (c: CardView) => void;
}) {
	const { ids, cards } = useGhostCards(column.seat);
	const { h, spots } = useMemo(() => ghostSpots(column, ids, cards), [column, ids, cards]);
	return ids.map((id) => {
		const p = spots.get(id);
		if (!p || h <= 0) return null;
		return (
			<TableCardView
				key={id}
				id={id}
				x={p.x}
				y={p.y}
				w={h * ASPECT_RATIO}
				h={h}
				z={p.z}
				onPress={onPress}
				onDoubleClick={onDoubleClick}
			/>
		);
	});
}

function Column({ column, first }: { column: GhostColumn; first: boolean }) {
	const { t } = useLang();
	const { other, seat, rect } = column;
	const key = other === null ? "" : String(other);
	const ghost = useTable((s) =>
		other === null ? s.general?.ghost : s.general?.extraGhosts[other],
	);
	const others = useTable((s) => s.general?.extraGhosts.length ?? 0);
	const attacked = useTable((s) => attackersOfGhost(s.general?.arrows ?? NONE, s.cards, other) > 0);
	const isTargeting = useScreen((s) => s.mode?.kind === "arrow");
	const mobile = useMobileTable();
	const canAsk = useCanAskToBlock(other, seat);
	const replaying = useReplay((s) => s.isActive !== null);
	if (!ghost?.board) return null;
	const narrow = rect.w < 260;
	const asking = canAsk && !replaying;
	// Sideways on a phone the side is a column at the left of the battlefield.
	const aside = mobile && rect.h > rect.w;
	return (
		<GhostMenu f={ghost} other={other} others={others}>
			<div
				role="group"
				className={cn(
					"absolute z-[1] rounded-xl border border-white/10 bg-black/35",
					isTargeting && "cursor-crosshair ring-2 ring-primary",
					attacked && !isTargeting && "border-rose-500/70",
				)}
				style={{ left: rect.x, top: rect.y, width: rect.w, height: rect.h }}
				// Dropping my creatures here attacks this ghost (`targeting.ts::attackGhostAt`).
				data-attack-ghost={key}
				onClick={() => chooseGhost(t, other)}
			>
				<div className="flex h-8 min-w-0 items-center gap-1 px-1 text-white">
					{first && !(asking && narrow) && (
						<WithTooltip content={t("Fold the ghosts' side")}>
							<button
								type="button"
								aria-label={t("Fold the ghosts' side")}
								onClick={(e) => {
									e.stopPropagation();
									foldGhosts(true);
								}}
								className="flex size-6 shrink-0 items-center justify-center rounded-md hover:bg-white/15"
							>
								<Icon icon="lucide:chevron-up" className="size-4" />
							</button>
						</WithTooltip>
					)}
					<StatTracker
						f={ghost}
						other={other}
						others={others}
						inSide
						narrow={mobile || rect.w < 330}
					/>
					{/* In a narrow line, what is asked takes the place of what can wait. */}
					{!(asking && narrow) && <ManaLine other={other} narrow={narrow} />}
					{asking && (
						<Button
							size="xs"
							className="ml-auto shrink-0"
							onClick={(e) => {
								e.stopPropagation();
								askToBlock(other);
							}}
						>
							<Icon icon="game-icons:shield" />
							{t("Does it block?")}
						</Button>
					)}
				</div>
				{/* The arrows that attack it arrive at its edge, not at its life. */}
				<span
					{...{ [GHOST_ATTRIBUTE]: key }}
					aria-hidden="true"
					className={cn(
						"pointer-events-none absolute size-0",
						aside ? "top-1/2 right-1" : "bottom-1 left-1/2",
					)}
				/>
			</div>
		</GhostMenu>
	);
}

/** «6 · 5 lands · 1 rock · 4 cards»: what the ghost has besides its creatures. */
function ManaLine({ other, narrow }: { other: number | null; narrow: boolean }) {
	const { t } = useLang();
	const board = useTable(
		(s) => (other === null ? s.general?.ghost : s.general?.extraGhosts[other])?.board,
	);
	if (!board) return null;
	const hand = board.hand.other;
	const stats: [string, string, number, boolean][] = [
		["lands", "game-icons:forest", board.lands, true],
		["rocks", "game-icons:crystal-cluster", board.rocks, board.rocks > 0],
		["hand", "lucide:hand", hand, !narrow],
	];
	return (
		<TapHelp
			side="bottom"
			help={
				<span className="flex flex-col gap-0.5">
					<span>{t("Turns played: {n}##ghost", { n: board.turns })}</span>
					<span>{t("Lands: {n}##ghost", { n: board.lands })}</span>
					<span>{t("Mana rocks: {n}##ghost", { n: board.rocks })}</span>
					<span>{t("Mana spent in its last turn: {n}", { n: board.spent })}</span>
					<span>{t("Cards in hand: {n}##ghost", { n: hand })}</span>
				</span>
			}
		>
			<span className="flex min-w-0 shrink items-center gap-1.5 overflow-hidden rounded-full bg-black/40 px-2 py-0.5 text-[11px] tabular-nums">
				{stats.map(
					([id, icon, n, shown]) =>
						shown && (
							<span key={id} className="flex shrink-0 items-center gap-0.5">
								<Icon icon={icon} className="size-3.5 opacity-80" />
								{n}
							</span>
						),
				)}
			</span>
		</TapHelp>
	);
}

/** Whether there is something to ask this ghost: it is attacked and has not said how it blocks. */
export function useCanAskToBlock(other: number | null, seat: PlayerId | null): boolean {
	return useTable((s) => {
		if (seat === null) return false;
		if (attackersOfGhost(s.general?.arrows ?? NONE, s.cards, other) === 0) return false;
		if (!canBlock(cardsIn(s, zoneOf(seat, "battlefield")), s.cards)) return false;
		return lastAnswer(s.log, endpointOf(other)) === null;
	});
}

export const askToBlock = (other: number | null) =>
	void perform({ type: "ghostBlocks", ghost: endpointOf(other) });
