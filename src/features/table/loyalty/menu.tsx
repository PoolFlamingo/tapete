import { useState } from "react";
import type { CardView } from "@/bindings/CardView";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { ContextMenuToggleItem } from "@/components/menu-toggle";
import {
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuShortcut,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
} from "@/components/ui/context-menu";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { actingSeat } from "../turn-control-logic";
import {
	abilitiesOf,
	canPay,
	costText,
	hasLoyalty,
	loyaltyOf,
	stepText,
	type Usable,
	waits,
} from "./logic";
import { activate, changeLoyalty, setLoyalty } from "./operations";

/**
 * **The loyalty in a planeswalker's menu** (Pablo, 2026-12-31): one more and one less, always at
 * hand, and its abilities, which change it and do by themselves what the table has understood of
 * them. An ability, once per turn; by hand, whenever.
 */
export function LoyaltyItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const mine = useTable((s) => c.controller === actingSeat(s));
	if (!hasLoyalty(c)) return null;
	const n = loyaltyOf(c);
	return (
		<>
			{mine && <AbilitiesSubmenu c={c} />}
			{/* The menu stays open: it is changed by several at a time. */}
			<ContextMenuItem
				onSelect={(e) => {
					e.preventDefault();
					void changeLoyalty(c.id, 1);
				}}
			>
				<Icon icon="ph:shield-plus" />
				{t("Raise loyalty")}
				<LoyaltyNow n={n} />
			</ContextMenuItem>
			<ContextMenuItem
				disabled={n <= 0}
				onSelect={(e) => {
					e.preventDefault();
					void changeLoyalty(c.id, -1);
				}}
			>
				<Icon icon="lucide:shield-minus" />
				{t("Lower loyalty")}
				<LoyaltyNow n={n} />
			</ContextMenuItem>
			<ContextMenuSeparator />
		</>
	);
}

/** The loyalty it has now, on the right. */
const LoyaltyNow = ({ n }: { n: number }) => (
	<span className="ml-auto pl-2 font-semibold tabular-nums">{n}</span>
);

function AbilitiesSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	const active = useTable((s) => s.general?.turn.active ?? null);
	const [anyway, setAnyway] = useState(false);
	const abilities = abilitiesOf(c, cards);
	const wait = waits(c, active);
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="game-icons:magic-swirl" />
				{t("Loyalty abilities")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-80 text-xs">
				{abilities.length === 0 && (
					<p className="px-2 py-1.5 text-muted-foreground">
						{t("The table does not know its abilities: change its loyalty by hand.")}
					</p>
				)}
				{abilities.map((u, i) => (
					<ContextMenuItem
						// The same card can say the same ability twice: they do not move.
						key={`${u.from.id}-${i}`}
						disabled={!canPay(c, u.ability.cost) || (wait !== null && !anyway)}
						onSelect={() => activate(c.id, u, anyway)}
						className="items-start gap-2"
					>
						<AbilityRow u={u} given={u.from.id !== c.id} />
					</ContextMenuItem>
				))}
				{wait !== null && abilities.length > 0 && (
					<>
						<ContextMenuSeparator />
						<p className="px-2 py-1 text-muted-foreground">
							{wait === "used"
								? t("It has already used one this turn.")
								: t("They are used in your turn.")}
						</p>
						<ContextMenuToggleItem
							checked={anyway}
							onCheckedChange={setAnyway}
							onSelect={(e) => e.preventDefault()}
						>
							<Icon icon="lucide:lock-open" />
							{t("Use one anyway")}
						</ContextMenuToggleItem>
					</>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => setLoyalty(c.id)}>
					<Icon icon="lucide:hash" />
					{t("Set loyalty…")}
					<ContextMenuShortcut>{loyaltyOf(c)}</ContextMenuShortcut>
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

/**
 * An ability: its cost, what the table does by itself and, if there is something left, what the
 * card says, in English like the rest of the texts that are read.
 */
function AbilityRow({ u, given }: { u: Usable; given: boolean }) {
	const { t } = useLang();
	const { ability, from } = u;
	const offers = from.origin?.info.offers ?? [];
	const steps = ability.does.map((s) => stepText(s, offers, t)).filter(Boolean);
	const cost = ability.cost ?? -1;
	return (
		<>
			<span
				className={cn(
					"min-w-8 shrink-0 rounded-md px-1 py-0.5 text-center font-bold tabular-nums",
					cost > 0
						? "bg-primary/20 text-primary"
						: cost < 0
							? "bg-destructive/20 text-destructive"
							: "bg-muted text-foreground",
				)}
			>
				{costText(ability.cost)}
			</span>
			<span className="flex min-w-0 flex-1 flex-col">
				{steps.length > 0 && <span className="font-medium">{steps.join(" · ")}</span>}
				{(steps.length === 0 || ability.byHand) && (
					<span className="line-clamp-3 text-muted-foreground">{ability.text}</span>
				)}
				{given && (
					<span className="truncate text-[10px] text-muted-foreground">{from.origin?.name}</span>
				)}
			</span>
		</>
	);
}
