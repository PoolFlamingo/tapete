import { useMemo, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardId } from "@/bindings/CardId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, cardsIn, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { destination, moveCards, positions, zoneOf } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { sortHand, useHandOrder } from "../hand-order";
import { CardMenu } from "../menus/card-menu";
import * as op from "../operations";
import { handHiddenByTurn, othersBattlefield, shownToEveryone } from "../privacy";
import { useScreen } from "../screen";
import { actingSeat } from "../turn-control-logic";
import { groupHand, type HandGroup, type HandGrouping, MAX_COST } from "./hand-logic";

/** How the hand was grouped last time (remembered for as long as the app lasts). */
let savedGrouping: HandGrouping = "type";

/**
 * **The whole hand on mobile** (table plan, B5.10): all the cards full screen,
 * grouped by type or by cost. Tapping one chooses it and reads it enlarged;
 * holding it (or its "⋯") opens its usual menu; at the bottom, what is most done
 * with the chosen one (play it, discard it). It is just another way of seeing
 * the hand: what is done with it is sent to Rust as always.
 */
export function FullHand() {
	const isOpen = useScreen((s) => s.layer === "hand");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useScreen.getState().setLayer(null)}>
			{isOpen && <HandContent />}
		</Dialog>
	);
}

function HandContent() {
	const { t } = useLang();
	// Always your own hand, even when viewing another board (with "Focus the active
	// player" the view jumps to the opponent on their turn). The spectator has no hand:
	// that of the board being viewed.
	// Whoever's turn I control, on their board: their hand (I play it).
	const me = useTable((s) => actingSeat(s) ?? boardOf(s));
	const ids = useTable(useShallow((s) => cardsIn(s, zoneOf(me, "hand"))));
	const cards = useTable((s) => s.cards);
	const online = useNet((s) => s.role !== null);
	const shown = useScreen((s) => s.shownHand);
	const isPrivate = useTable((s) => handHiddenByTurn(s, me, online, shown));
	const name = useTable((s) => s.players[me]?.name ?? "");
	const own = useTable((s) => actingSeat(s) === me);
	const chosen = useTable((s) => (s.selection.length === 1 ? (s.selection[0] ?? null) : null));
	const [by, setBy] = useState<HandGrouping>(savedGrouping);
	// Within each group, the order chosen for the hand (`hand-order.ts`).
	const sort = useUi((s) => s.table.handSort);
	const manual = useHandOrder((s) => s.hands[me]);
	const visibleItems = useMemo(
		// What has been shown to everyone is not covered.
		() => sortHand(isPrivate ? shownToEveryone(ids, cards) : ids, cards, sort, manual),
		[isPrivate, ids, cards, sort, manual],
	);
	const groups = useMemo(
		() =>
			groupHand(
				visibleItems.flatMap((id) => (cards[id] ? [cards[id]] : [])),
				by,
			),
		[visibleItems, cards, by],
	);
	const isInHand = chosen !== null && ids.includes(chosen);
	const title = (g: HandGroup) => groupTitle(g, t);
	const chooseGrouping = (p: HandGrouping) => {
		savedGrouping = p;
		setBy(p);
	};

	return (
		<AdaptiveDialog
			className="flex flex-col gap-2.5 sm:max-w-3xl"
			unsavedChanges={false}
			data-tutorial="table-full-hand"
		>
			<DialogTitle className="flex items-center gap-2 pr-10 text-sm">
				<Icon icon="lucide:hand" className="size-4" />
				{ids.length === 1 ? t("One card in hand") : t("{n} cards in hand", { n: ids.length })}
				<span className="ml-auto flex gap-1" role="tablist">
					{(
						[
							["type", t("By type")],
							["cost", t("By cost")],
						] as const
					).map(([id, text]) => (
						<button
							key={id}
							type="button"
							role="tab"
							aria-selected={by === id}
							onClick={() => chooseGrouping(id)}
							className={cn(
								"min-h-11 rounded-lg border px-3 text-xs font-medium",
								by === id ? "border-primary bg-primary text-primary-foreground" : "bg-muted/40",
							)}
						>
							{text}
						</button>
					))}
				</span>
			</DialogTitle>
			<DialogDescription className="sr-only">
				{t("Tap a card to choose and read it; hold it to see its menu.")}
			</DialogDescription>
			<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
				<div className="flex flex-col gap-3 p-1">
					{isPrivate && (
						<Button
							variant="outline"
							onClick={() => useScreen.getState().showHand(me)}
							className="self-start"
						>
							<Icon icon="lucide:eye" className="size-4" />
							{t("{name}'s hand: click to see it", { name: name })}
						</Button>
					)}
					{!isPrivate && ids.length === 0 && (
						<p className="p-6 text-center text-xs text-muted-foreground">
							{own ? t("You have no cards in your hand.") : t("You can't see this player's hand.")}
						</p>
					)}
					{groups.map((g) => (
						<section key={`${g.by}:${g.key}`} className="flex flex-col gap-1.5">
							<h3 className="text-xs font-semibold text-muted-foreground">
								{title(g)} · {g.ids.length}
							</h3>
							<div className="flex flex-wrap gap-2.5">
								{g.ids.map((id) => (
									<HandCardTile key={id} id={id} />
								))}
							</div>
						</section>
					))}
				</div>
			</ScrollArea>
			{isInHand && chosen !== null && <SelectedCardActions id={chosen} />}
		</AdaptiveDialog>
	);
}

function groupTitle(g: HandGroup, t: (s: string, v?: Record<string, string | number>) => string) {
	if (g.by === "type") {
		switch (g.key) {
			case "land":
				return t("Lands");
			case "creature":
				return t("Creatures");
			case "planeswalker":
				return t("Planeswalkers");
			case "instant":
				return t("Instants");
			case "sorcery":
				return t("Sorceries");
			case "artifact":
				return t("Artifacts");
			case "enchantment":
				return t("Enchantments");
			case "battle":
				return t("Battles");
			default:
				return t("Other##feminine");
		}
	}
	if (g.key === "lands") return t("Lands");
	return g.key >= MAX_COST ? t("Cost {n} or more", { n: MAX_COST }) : t("Cost {n}", { n: g.key });
}

/** A card in the hand: a tap chooses and reads it; holding it opens its menu. */
function HandCardTile({ id }: { id: CardId }) {
	const c = useTable((s) => s.cards[id]);
	const chosen = useTable((s) => s.selection.length === 1 && s.selection[0] === id);
	if (!c) return null;
	return (
		<CardMenu c={c}>
			<div
				data-hand-card={id}
				{...enlargeHandlers(id)}
				onClick={() => useTable.getState().select([id])}
				className={cn(
					"relative h-40 w-28 shrink-0 overflow-hidden rounded-card shadow-lg",
					chosen && "ring-3 ring-primary ring-offset-2 ring-offset-background",
				)}
			>
				<CardImage image={visibleFace(c)} width={244} name={c.origin?.name} />
			</div>
		</CardMenu>
	);
}

/** What is most done with the chosen hand card, at hand. */
function SelectedCardActions({ id }: { id: CardId }) {
	const { t } = useLang();
	const c = useTable((s) => s.cards[id]);
	const noPermission = useTable((s) => (c ? othersBattlefield(s, c) : true));
	const looking = useNet((s) => s.role === "spectator");
	if (!c || looking) return null;
	const openMenu = () => {
		const el = document.querySelector<HTMLElement>(`[data-hand-card="${id}"]`);
		const r = el?.getBoundingClientRect();
		el?.dispatchEvent(
			new MouseEvent("contextmenu", {
				bubbles: true,
				cancelable: true,
				clientX: (r?.left ?? 0) + (r?.width ?? 0) / 2,
				clientY: (r?.top ?? 0) + (r?.height ?? 0) / 2,
			}),
		);
	};
	return (
		<div className="flex shrink-0 items-center justify-between gap-2">
			<span className="min-w-0 flex-1 truncate text-xs font-medium">
				{c.origin?.name ?? t("Card")}
			</span>
			<div className="flex shrink-0 gap-1.5">
				<Button
					disabled={noPermission}
					onClick={() => void moveCards([id], destination("battlefield", positions.top, c.owner))}
				>
					<Icon icon="lucide:play" className="size-4" />
					{t("Play")}
				</Button>
				<Button
					variant="outline"
					disabled={noPermission}
					onClick={() => void op.moveToZone(id, "graveyard")}
				>
					<Icon icon="game-icons:tombstone" className="size-4" />
					{t("To graveyard")}
				</Button>
				<Button variant="outline" size="icon" aria-label={t("Card menu")} onClick={openMenu}>
					<Icon icon="lucide:ellipsis" className="size-4" />
				</Button>
			</div>
		</div>
	);
}
