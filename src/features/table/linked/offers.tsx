import { useEffect, useState } from "react";
import { create } from "zustand";
import { useShallow } from "zustand/react/shallow";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { NONE, type Table, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { useScreen } from "../screen";
import { useMobileTable } from "../table-format";
import { actingSeat } from "../turn-control-logic";
import { isApplied, isOnBattlefield, type Numbered, offersAt, visibleOffers } from "./logic";
import { loadSubtypes, offerText, pairGivesText, useSubtypes } from "./names";
import { applyOffer, pair } from "./operations";
import { isUnpaired, matesOf, type OfferedPair, pairsOfferedBy } from "./pairs";

/**
 * **What a card's text gives is offered with a button** (Pablo, 2026-12-21): when one of mine
 * enters, is attached or resolves, a notice says what has been understood and one tap links it.
 * 🛑 It never applies anything by itself, and what is not offered in time is still in the card's
 * menu («Effects»). Settings > Table turns the notices off (`offerBonus`). Pairing (Soulbond) is
 * offered here too: by the rules it is a «you may».
 */

/** How long the notice stays after the last thing added to it. */
const OFFER_MS = 25_000;

type OfferedText = { card: CardId; i: number };
type Offered = OfferedText | OfferedPair;

export const useOffers = create<{ items: Offered[]; until: number }>(() => ({
	items: [],
	until: 0,
}));

const same = (a: Offered, b: Offered) =>
	a.card === b.card && ("i" in a ? "i" in b && a.i === b.i : "pair" in b && a.pair === b.pair);

function add(items: Offered[]) {
	if (items.length === 0) return;
	useOffers.setState((s) => ({
		items: [...s.items.filter((x) => !items.some((y) => same(x, y))), ...items],
		until: Date.now() + OFFER_MS,
	}));
}

const drop = (x: Offered) =>
	useOffers.setState((s) => ({ items: s.items.filter((y) => !same(x, y)) }));
const clear = () => useOffers.setState({ items: [] });

/**
 * What the change from one view to the next (one event) offers to `me`. Pure: the watcher only
 * decides whether to look.
 */
export function offeredBy(prev: Table, next: Table, me: number | null): OfferedText[] {
	if (me === null || prev.cards === next.cards) return [];
	const linked = next.general?.linked ?? NONE;
	const holds = next.general?.holds ?? NONE;
	const combat = next.variants?.combat === true;
	const out: OfferedText[] = [];
	const take = (c: CardView, moment: "enters" | "attached" | "spell") =>
		out.push(...offersAt(c, moment, linked, holds, combat).map((x) => ({ card: c.id, i: x.i })));
	for (const c of Object.values(next.cards)) {
		const before = prev.cards[c.id];
		if (c === before || c.controller !== me) continue;
		if (isOnBattlefield(c)) {
			// Turned over or face up now, what it says is new too. Only changing controller is not
			// entering: its effects follow it.
			const entered =
				!isOnBattlefield(before) || before?.face !== c.face || (before.faceDown && !c.faceDown);
			if (entered) take(c, "enters");
			if (c.attachedTo !== null && c.attachedTo !== before?.attachedTo) take(c, "attached");
		} else if (
			before?.zone.type === "common" &&
			before.zone.zone === "stack" &&
			c.zone.type === "owned" &&
			!c.ability
		) {
			take(c, "spell");
		}
	}
	return out;
}

/** Looks at each event of the game and offers what it brings. */
export function useOfferWatcher() {
	// The names of the types, for what is offered and for the log.
	const { lang } = useLang();
	useEffect(() => {
		void loadSubtypes(lang);
	}, [lang]);
	useEffect(() => {
		const stop = useTable.subscribe((s, prev) => {
			if (s.version === prev.version || !useUi.getState().table.offerBonus) return;
			if (useReplay.getState().isActive || useNet.getState().role === "spectator") return;
			// One event more, and not an undo or a whole view (reconnecting, another game, another
			// seat): nothing has entered then.
			const last = s.log.at(-1);
			const oneMore =
				prev.isActive && prev.me === s.me && s.version === prev.version + 1 && last !== undefined;
			if (!oneMore || last.change.type !== "action") return;
			// A spell that was countered goes to the graveyard without resolving.
			const action =
				last.change.action.type === "perPlayer"
					? last.change.action.action.type
					: last.change.action.type;
			const found = offeredBy(prev, s, actingSeat(s));
			add([
				...(action === "resolve" ? found : found.filter((x) => isOnBattlefield(s.cards[x.card]))),
				...pairsOfferedBy(prev, s, actingSeat(s)),
			]);
		});
		return () => {
			stop();
			clear();
		};
	}, []);
}

/** A line of the notice. */
type Line = {
	key: string;
	card: CardView;
	text: string;
	button: string;
	/** It asks for nothing and does not exclude another one: «Apply all» does it too. */
	direct: boolean;
	/** It goes on at the table (a creature, a target): the sheet of the phone gets out of the way. */
	chooses: boolean;
	run: () => void;
};

/**
 * With whom an offered pair would be: a name, "" if it is to be chosen, or `null` if it is no longer
 * possible (one has left or is already paired).
 */
function mateOf(s: Table, x: OfferedPair): string | null {
	const [me, pairs] = [actingSeat(s) ?? 0, s.general?.pairs];
	if (x.pair === null) return matesOf(x.card, s.cards, pairs, me).length > 0 ? "" : null;
	const mate = s.cards[x.pair];
	const both = [s.cards[x.card], mate].every((c) => isUnpaired(c, s.cards, pairs, me));
	return both ? (mate?.origin?.name ?? "") : null;
}

/** The offers of the notice that still make sense: the card is there and nobody has applied them. */
function useCurrent(): Line[] {
	const { t } = useLang();
	const items = useOffers((s) => s.items);
	const cards = useTable(useShallow((s) => items.map((x) => s.cards[x.card])));
	const mates = useTable(useShallow((s) => items.map((x) => ("pair" in x ? mateOf(s, x) : null))));
	const linked = useTable((s) => s.general?.linked ?? NONE);
	const holds = useTable((s) => s.general?.holds ?? NONE);
	return items.flatMap((item, k): Line[] => {
		const card = cards[k];
		if (!card) return [];
		if ("pair" in item) {
			const mate = mates[k];
			if (mate == null) return [];
			const what = mate === "" ? t("Pair with…") : t("Pair with {card}", { card: mate });
			const gives = pairGivesText(card, t);
			return [
				{
					key: `${card.id}-pair-${item.pair}`,
					card,
					text: gives ? `${what} · ${gives}` : what,
					button: mate === "" ? t("Choose…") : t("Pair##verb"),
					direct: false,
					chooses: mate === "",
					run: () => {
						drop(item);
						pair(card.id, item.pair);
					},
				},
			];
		}
		const x = visibleOffers(card).find((o) => o.i === item.i);
		if (!x || isApplied(linked, holds, card.id, x)) return [];
		if (x.offer.when !== "spell" && !isOnBattlefield(card)) return [];
		return [
			{
				key: `${card.id}-${x.i}`,
				card,
				text: offerText(x.offer, t),
				button: asks(x) ? t("Choose…") : t("Apply##effect"),
				direct: !asks(x),
				chooses: asks(x),
				run: () => {
					drop(item);
					applyOffer(card.id, x);
				},
			},
		];
	});
}

/** Whether applying it asks for something first (a type, a target). */
const asks = (x: Numbered) => {
	const { does, chooseType } = x.offer;
	return does.type === "empower" ? does.n === null : does.type !== "effect" || chooseType;
};

/** The notice: one for everything that is offered, however many cards entered. */
export function OfferNotice() {
	const { t } = useLang();
	const until = useOffers((s) => s.until);
	const current = useCurrent();
	const mobile = useMobileTable();
	const [sheet, setSheet] = useState(false);
	// Choosing on the table, the notice would cover some of the cards to choose from.
	const isChoosing = useScreen((s) => s.mode !== null);
	useSubtypes((s) => s.names);
	const any = current.length > 0;
	useEffect(() => {
		if (!any) return setSheet(false);
		// While it is being read it does not go away.
		if (sheet) return;
		const id = window.setTimeout(clear, Math.max(0, until - Date.now()));
		return () => window.clearTimeout(id);
	}, [any, until, sheet]);
	if (!any || isChoosing) return null;
	// What asks for something (a type, a target) goes one by one.
	const direct = current.filter((l) => l.direct);
	const rows = (
		<ul className="flex flex-col gap-1.5 p-0.5">
			{current.map((l) => (
				<li key={l.key} className="flex items-center gap-2">
					<span className="min-w-0 flex-1">
						<span className="block truncate font-semibold">{l.card.origin?.name}</span>
						<span className="line-clamp-2 text-muted-foreground">{l.text}</span>
					</span>
					<Button
						size="sm"
						className="shrink-0"
						onClick={() => {
							if (l.chooses) setSheet(false);
							l.run();
						}}
					>
						{l.button}
					</Button>
				</li>
			))}
		</ul>
	);
	const all = direct.length > 1 && (
		<Button
			size="sm"
			variant="outline"
			className="mt-1.5 w-full"
			onClick={() => {
				for (const l of direct) l.run();
			}}
		>
			{t("Apply all")}
		</Button>
	);
	const [first] = current;
	// On the phone the board is what matters: one row for a single offer and, for several, a chip
	// that opens them.
	if (mobile && first) {
		return (
			<>
				<div className="pointer-events-auto flex max-w-[min(100%,32rem)] items-center gap-1.5 rounded-xl border-2 border-primary bg-popover py-0.5 pr-0.5 pl-2.5 text-xs text-popover-foreground shadow-2xl">
					<Icon icon="lucide:link-2" className="size-4 shrink-0 text-primary" />
					{current.length === 1 ? (
						<>
							<span className="line-clamp-2 min-w-0 flex-1">
								<b>{first.card.origin?.name}</b> {first.text}
							</span>
							<Button size="sm" className="shrink-0" onClick={first.run}>
								{first.button}
							</Button>
						</>
					) : (
						<Button size="sm" variant="ghost" onClick={() => setSheet(true)}>
							{t("What it gives")} ({current.length})
						</Button>
					)}
					<Button size="icon-sm" variant="ghost" aria-label={t("Dismiss")} onClick={clear}>
						<Icon icon="lucide:x" />
					</Button>
				</div>
				<MenuSheet isOpen={sheet} onClose={() => setSheet(false)} title={t("What it gives")}>
					<div className="text-xs">
						{rows}
						{all}
					</div>
				</MenuSheet>
			</>
		);
	}
	return (
		<div className="pointer-events-auto w-[21rem] max-w-full rounded-xl border-2 border-primary bg-popover p-2.5 text-xs text-popover-foreground shadow-2xl">
			<div className="mb-1.5 flex items-center gap-1.5">
				<Icon icon="lucide:link-2" className="size-3.5 text-primary" />
				<span className="min-w-0 flex-1 truncate text-[10px] font-semibold tracking-wide text-primary uppercase">
					{t("What it gives")}
				</span>
				<Button size="icon-xs" variant="ghost" aria-label={t("Dismiss")} onClick={clear}>
					<Icon icon="lucide:x" />
				</Button>
			</div>
			<ScrollArea viewportClassName="max-h-[30vh]">{rows}</ScrollArea>
			{all}
		</div>
	);
}
