import { useState } from "react";
import type { Prices } from "@/bindings/Prices";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { FilterBlock, FriendList, StatFigure, selectInDeck } from "./parts";
import { PriceBasisSelect } from "./price-basis-select";
import { type Currency, currencyFormat, TYPES } from "./texts";

/** How many rows show before “Show all”. */
const FIRST_COUNT = 25;

/**
 * Total price, by type, by price range and card by card: the statistics' tab and the breakdown
 * of a game list. `copies` is how many cards with data there are; `selectable`, whether a row
 * can select its copies in the deck.
 */
export function PriceList({
	prices: pr,
	copies,
	coin: currency,
	selectable = true,
}: {
	prices: Prices;
	copies: number;
	coin: Currency;
	selectable?: boolean;
}) {
	const { t, lang } = useLang();
	const [all, setShowAll] = useState(false);
	const money = currencyFormat(lang, currency);
	const total = currency === "eur" ? pr.totalEur : pr.totalUsd;
	const without = currency === "eur" ? pr.withoutEur : pr.withoutUsd;
	const unitPrice = (c: (typeof pr.cards)[number]) => (currency === "eur" ? c.eur : c.usd);
	const cards = [...pr.cards].sort(
		(a, b) => (unitPrice(b) ?? 0) * b.count - (unitPrice(a) ?? 0) * a.count,
	);
	const visibleList = all ? cards : cards.slice(0, FIRST_COUNT);
	const more = cards[0];
	const pricedCount = copies - without;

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
				<PriceBasisSelect />
				<p className="min-w-0 flex-1 text-[11px] text-muted-foreground">
					{t(
						"Scryfall prices (Cardmarket in euros, TCGplayer in dollars), non-foil unless the printing only exists in foil. Updated once a day.",
					)}
				</p>
			</div>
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
				title={t("Cards, from most to least expensive")}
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
							<th className="py-1 text-right font-semibold">{t("Each")}</th>
							<th className="py-1 text-right font-semibold">{t("Total")}</th>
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
									<td className="max-w-0 truncate py-1 pl-2.5">{c.name}</td>
									<td className="py-1 text-right font-mono tabular-nums">
										{u != null ? money.format(u) : "—"}
									</td>
									<td className="py-1 text-right font-mono font-medium tabular-nums">
										{u != null ? money.format(u * c.count) : "—"}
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
