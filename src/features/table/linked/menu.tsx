import type { CardView } from "@/bindings/CardView";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
} from "@/components/ui/context-menu";
import { NONE, useTable } from "@/stores/table-store";
import { actionTargets } from "../actions";
import { useScreen } from "../screen";
import { actingSeat } from "../turn-control-logic";
import { isApplied, visibleOffers } from "./logic";
import { offerText } from "./names";
import * as op from "./operations";
import { matesOf, partnerOf } from "./pairs";

/**
 * «Effects» of a battlefield card: what its text gives (one tap), giving something by hand,
 * exiling or stealing while it is there, and the ones it has now.
 */
export function EffectsSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	const linked = useTable((s) => s.general?.linked ?? NONE);
	const holds = useTable((s) => s.general?.holds ?? NONE);
	const offers = visibleOffers(c);
	const has =
		(c.linked?.length ?? 0) > 0 ||
		linked.some((l) => l.effect.source === c.id) ||
		holds.some((h) => h.source === c.id);
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:link-2" />
				{t("Effects")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-72 text-xs">
				<PairItem c={c} />
				{offers.map((x) => {
					const done = isApplied(linked, holds, c.id, x);
					return (
						<ContextMenuItem
							key={x.i}
							disabled={done}
							onSelect={() => op.applyOffer(c.id, x)}
							className="items-start"
						>
							<Icon icon={done ? "lucide:check" : "lucide:sparkles"} className="mt-0.5" />
							<span className="line-clamp-2 min-w-0">{offerText(x.offer, t)}</span>
						</ContextMenuItem>
					);
				})}
				{offers.length > 0 && <ContextMenuSeparator />}
				<ContextMenuItem
					onSelect={() => useScreen.getState().open({ kind: "linkEffect", source: c.id })}
				>
					<Icon icon="lucide:plus" />
					{t("Give an effect…")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.holdChosen(c.id, "exile", { type: "whileSource" })}>
					<Icon icon="game-icons:portal" />
					{t("Exile something until it leaves…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => op.holdChosen(c.id, "control", { type: "whileControlled" })}
				>
					<Icon icon="lucide:hand" />
					{t("Take control while it stays…")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.keepTapped(c.id)}>
					<Icon icon="game-icons:padlock" />
					{t("Keep something from untapping…")}
				</ContextMenuItem>
				<ContextMenuSeparator />
				<EffectsOfItem c={c} disabled={!has} />
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

/** «Pair with…» for a creature that has someone to be paired with, or undoing its pair. */
function PairItem({ c }: { c: CardView }) {
	const { t } = useLang();
	const mate = useTable((s) => {
		const id = partnerOf(s.general?.pairs, c.id);
		return id === null ? null : (s.cards[id]?.origin?.name ?? t("a card"));
	});
	const canPair = useTable(
		(s) => matesOf(c.id, s.cards, s.general?.pairs, actingSeat(s) ?? 0).length > 0,
	);
	if (mate === null && !canPair) return null;
	return (
		<>
			<ContextMenuItem onSelect={() => (mate === null ? op.pair(c.id) : void op.unpair(c.id))}>
				<Icon icon="game-icons:linked-rings" />
				<span className="min-w-0 truncate">
					{mate === null ? t("Pair with…") : t("Unpair from {card}", { card: mate })}
				</span>
			</ContextMenuItem>
			<ContextMenuSeparator />
		</>
	);
}

/** The effects that a card has or gives, also someone else's. */
export function EffectsOfItem({ c, disabled }: { c: CardView; disabled?: boolean }) {
	const { t } = useLang();
	return (
		<ContextMenuItem
			disabled={disabled}
			onSelect={() => useScreen.getState().open({ kind: "tableEffects", card: c.id })}
		>
			<Icon icon="lucide:list" />
			{t("The effects it has…")}
		</ContextMenuItem>
	);
}

/** A spell of mine on the stack or already in the graveyard: what it does, with one tap. */
export function SpellEffectItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const offers = visibleOffers(c).filter((x) => x.offer.when === "spell");
	if (offers.length === 0) return null;
	return (
		<>
			{offers.map((x) => (
				<ContextMenuItem key={x.i} onSelect={() => op.applyOffer(c.id, x)} className="items-start">
					<Icon icon="lucide:sparkles" className="mt-0.5" />
					<span className="line-clamp-2 min-w-0">{offerText(x.offer, t)}</span>
				</ContextMenuItem>
			))}
			<ContextMenuSeparator />
		</>
	);
}

/** «Exile until a card leaves…», from the card that is exiled. */
export function ExileUntilItem({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<ContextMenuItem onSelect={() => op.exileUntilLeaves(actionTargets(c.id))}>
			<Icon icon="game-icons:portal" />
			{t("Exile until a card leaves…")}
		</ContextMenuItem>
	);
}
