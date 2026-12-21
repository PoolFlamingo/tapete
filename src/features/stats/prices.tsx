import { useState } from "react";
import type { Prices } from "@/bindings/Prices";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { WithHelp } from "@/components/with-help";
import { isLang, localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { bracketRank, CardBracketButton } from "./card-bracket";
import { usePriceBasis } from "./currency";
import { FilterBlock, FriendList, StatFigure, selectInDeck } from "./parts";
import { PriceBasisSelect } from "./price-basis-select";
import { PriceOrigin, priceFrom } from "./price-origin";
import { type Currency, currencyFormat, TYPES } from "./texts";

/**
 * The price of one copy, in its own column; upright on a phone it has no room (the names were cut
 * to four letters) and goes under the total, only where there are several copies.
 */
const EACH_COLUMN = "portrait:[[data-form-factor=phone]_&]:hidden";
const EACH_UNDER_TOTAL = "hidden portrait:[[data-form-factor=phone]_&]:block";

/** How many rows show before “Show all”. */
const FIRST_COUNT = 25;

/**
 * Total price, by type, by price range and card by card (with its bracket and legal formats): the
 * statistics' tab and the breakdown of a game list. `copies` is how many cards with data there are; `selectable`, whether a row
 * can select its copies in the deck.
 */
export function PriceList({
	prices: pr,
	copies,
	coin: currency,
	selectable = true,
	onRefresh,
}: {
	prices: Prices;
	copies: number;
	coin: Currency;
	selectable?: boolean;
	/**
	 * «Update prices»: asks Scryfall for every price again. Prices already got are never asked for
	 * again by themselves (only what is missing: a new card, another printing).
	 */
	onRefresh: () => void;
}) {
	const { t, lang } = useLang();
	const [all, setShowAll] = useState(false);
	const [byBracket, setByBracket] = useState(false);
	const money = currencyFormat(lang, currency);
	const total = currency === "eur" ? pr.totalEur : pr.totalUsd;
	const without = currency === "eur" ? pr.withoutEur : pr.withoutUsd;
	const unitPrice = (c: (typeof pr.cards)[number]) => (currency === "eur" ? c.eur : c.usd);
	const byPrice = [...pr.cards].sort(
		(a, b) => (unitPrice(b) ?? 0) * b.count - (unitPrice(a) ?? 0) * a.count,
	);
	// Only in Commander (the other formats have no brackets).
	const withBracket = pr.cards.some((c) => c.bracket);
	const sortedByBracket = withBracket && byBracket;
	// The sort is stable: within a bracket, from most to least expensive.
	const cards = sortedByBracket
		? [...byPrice].sort((a, b) => bracketRank(b) - bracketRank(a))
		: byPrice;
	const visibleList = all ? cards : cards.slice(0, FIRST_COUNT);
	const more = byPrice[0];
	const pricedCount = copies - without;
	const basis = usePriceBasis((b) => b.basis);
	const dateFormat = new Intl.DateTimeFormat(localeOf(isLang(lang) ? lang : "en"), {
		dateStyle: "medium",
	});
	// Copies whose printing has no price and count with the cheapest one.
	const withoutOwn = pr.cards
		.filter((c) => priceFrom(c, currency)?.why === "chosenHasNone")
		.reduce((n, c) => n + c.count, 0);
	const withImagePrice = pr.cards.some((c) => c.imagePrice);

	return (
		<div className="flex flex-col gap-2.5">
			<div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
				<StatFigure title={t("Total")} value={money.format(total)} />
				<StatFigure
					title={t("Average per card")}
					value={money.format(pricedCount > 0 ? total / pricedCount : 0)}
				/>
				<StatFigure
					title={t("Most expensive")}
					value={more && unitPrice(more) != null ? money.format(unitPrice(more) ?? 0) : "—"}
					note={more?.name}
				/>
				<StatFigure
					title={t("No price")}
					value={String(without)}
					note={t("copies with no {currency} price", { currency: currency.toUpperCase() })}
				/>
			</div>
			<div className="flex flex-col gap-1.5 sm:flex-row sm:items-center sm:gap-2.5">
				<div className="flex items-center gap-1.5">
					<PriceBasisSelect />
					<WithHelp
						content={t(
							"Prices already got are kept and not asked for again by themselves: only new cards or cards that changed printing are. This asks Scryfall for all of them again, little by little.",
						)}
					>
						<Button
							size="sm"
							variant="outline"
							className="h-7 shrink-0 text-xs"
							disabled={pr.pending > 0}
							onClick={onRefresh}
						>
							<Icon icon="lucide:refresh-cw" className={cn(pr.pending > 0 && "animate-spin")} />
							{t("Update prices")}
						</Button>
					</WithHelp>
				</div>
				<p className="min-w-0 flex-1 text-[11px] text-muted-foreground">
					{t(
						"Scryfall prices (Cardmarket in euros, TCGplayer in dollars), non-foil unless the printing only exists in foil.",
					)}
					{pr.asOf != null && (
						<> {t("Prices from {date}.", { date: dateFormat.format(new Date(pr.asOf)) })}</>
					)}
				</p>
			</div>
			{(pr.pending > 0 || (basis === "chosen" && withoutOwn > 0) || withImagePrice) && (
				<div className="flex flex-col gap-1 text-[11px] text-muted-foreground">
					{pr.pending > 0 && (
						<p className="flex items-center gap-1.5">
							<Icon icon="lucide:loader-2" className="size-3 shrink-0 animate-spin" />
							{t(
								"Getting the price of {n} copies on other printings from Scryfall, in the background: the figures update as they arrive.",
								{ n: pr.pending },
							)}
						</p>
					)}
					{basis === "chosen" && withoutOwn > 0 && (
						<p>
							{t(
								"{n} copies have no price on their printing: they count with their cheapest playable printing (marked).",
								{ n: withoutOwn },
							)}
						</p>
					)}
					{withImagePrice && (
						<p>
							{t(
								"«Your image» is what the printing of a custom image costs: the price of its look, not in the total.",
							)}
						</p>
					)}
				</div>
			)}
			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock title={t("By type")}>
					<FriendList
						format={(n) => money.format(n)}
						width="6.5rem"
						rows={pr.byType
							.map((p) => ({
								k: p.key,
								n: currency === "eur" ? p.eur : p.usd,
								txt: t(TYPES[p.key]?.name ?? p.key),
								className: TYPES[p.key]?.className,
							}))
							.sort((a, b) => b.n - a.n)}
					/>
				</FilterBlock>
				<FilterBlock title={t("Copies by price (euros)")}>
					<FriendList
						width="5rem"
						rows={pr.buckets.map((b) => ({ k: b.key, n: b.count, txt: `${b.key} €` }))}
					/>
				</FilterBlock>
			</div>
			<FilterBlock
				title={
					sortedByBracket
						? t("Cards, from highest to lowest bracket")
						: t("Cards, from most to least expensive")
				}
				extra={
					cards.length > FIRST_COUNT && (
						<Button size="xs" variant="ghost" onClick={() => setShowAll((v) => !v)}>
							{all ? t("Show fewer") : t("Show all ({n})", { n: cards.length })}
						</Button>
					)
				}
			>
				<table className="w-full text-xs">
					<thead>
						<tr className="text-[10px] text-muted-foreground uppercase">
							<th className="w-8 py-1 text-right font-semibold">#</th>
							<th className="py-1 pl-2.5 text-left font-semibold">{t("Card")}</th>
							<th className="px-1 py-1 text-center font-semibold">
								{withBracket ? (
									<WithTooltip
										content={
											sortedByBracket
												? t("Sort by price")
												: t(
														"The lowest bracket each card lets the deck be in. Press to sort by bracket.",
													)
										}
									>
										<button
											type="button"
											aria-pressed={sortedByBracket}
											className={cn(
												"inline-flex items-center gap-0.5 text-[10px] font-semibold uppercase hover:text-foreground",
												sortedByBracket && "text-foreground",
											)}
											onClick={() => setByBracket((v) => !v)}
										>
											{t("Bracket")}
											<Icon
												icon={sortedByBracket ? "lucide:arrow-down" : "lucide:arrow-up-down"}
												className="size-3"
											/>
										</button>
									</WithTooltip>
								) : (
									t("Formats")
								)}
							</th>
							<th className={cn("py-1 pl-2.5 text-right font-semibold sm:pl-8", EACH_COLUMN)}>
								{t("Each")}
							</th>
							<th className="py-1 pl-2.5 text-right font-semibold sm:pl-8">{t("Total")}</th>
							{selectable && <th className="w-8" />}
						</tr>
					</thead>
					<tbody>
						{visibleList.map((c) => {
							const u = unitPrice(c);
							return (
								<tr key={c.name} className="group border-t border-border/50">
									<td className="py-1 text-right font-mono text-muted-foreground tabular-nums">
										{c.count}
									</td>
									<td className="w-full max-w-0 py-1 pl-2.5">
										<span className="flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-0.5">
											<span className="min-w-0 truncate [[data-form-factor=phone]_&]:whitespace-normal">
												{c.name}
											</span>
											<PriceOrigin card={c} currency={currency} />
										</span>
									</td>
									<td className="px-1 py-1 text-center">
										<CardBracketButton card={c} />
									</td>
									<td
										className={cn(
											"whitespace-nowrap py-1 pl-2.5 text-right font-mono tabular-nums sm:pl-8",
											EACH_COLUMN,
										)}
									>
										{u != null ? money.format(u) : "—"}
									</td>
									<td className="whitespace-nowrap py-1 pl-2.5 text-right font-mono font-medium tabular-nums sm:pl-8">
										{u != null ? money.format(u * c.count) : "—"}
										{u != null && c.count > 1 && (
											<span
												className={cn(
													"text-[10px] font-normal text-muted-foreground",
													EACH_UNDER_TOTAL,
												)}
											>
												{c.count} × {money.format(u)}
											</span>
										)}
									</td>
									{selectable && (
										<td className="py-0.5 text-right">
											<WithTooltip content={t("Select in the deck")}>
												<Button
													size="icon-xs"
													variant="ghost"
													aria-label={t("Select in the deck")}
													// touch: without a mouse there is no row “hover”; the button is
													// always visible.
													className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 [[data-touch]_&]:opacity-100"
													onClick={() =>
														selectInDeck(
															c.ids,
															t("{n} cards selected: {filter}", {
																n: c.ids.length,
																filter: c.name,
															}),
														)
													}
												>
													<Icon icon="lucide:mouse-pointer-click" />
												</Button>
											</WithTooltip>
										</td>
									)}
								</tr>
							);
						})}
					</tbody>
				</table>
			</FilterBlock>
		</div>
	);
}
