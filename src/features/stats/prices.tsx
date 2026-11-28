import { useState } from "react";
import type { DeckStats } from "@/bindings/DeckStats";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { FilterBlock, FriendList, StatFigure, selectInDeck } from "./parts";
import { type Currency, currencyFormat, TYPES } from "./texts";

/** Cuántas filas salen antes de «Ver todas». */
const FIRST_COUNT = 25;

/** Precio total, por tipo, por tramo y carta a carta. */
export function PriceList({ s, moneda: currency }: { s: DeckStats; moneda: Currency }) {
	const { t, lang } = useLang();
	const [all, setShowAll] = useState(false);
	const money = currencyFormat(lang, currency);
	const pr = s.prices;
	const total = currency === "eur" ? pr.totalEur : pr.totalUsd;
	const without = currency === "eur" ? pr.withoutEur : pr.withoutUsd;
	const unitPrice = (c: (typeof pr.cards)[number]) => (currency === "eur" ? c.eur : c.usd);
	const cards = [...pr.cards].sort(
		(a, b) => (unitPrice(b) ?? 0) * b.count - (unitPrice(a) ?? 0) * a.count,
	);
	const visibleList = all ? cards : cards.slice(0, FIRST_COUNT);
	const more = cards[0];
	const pricedCount = s.cards - without;

	return (
		<div className="flex flex-col gap-2.5">
			<div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
				<StatFigure titulo={t("Total")} valor={money.format(total)} />
				<StatFigure
					titulo={t("Media por carta")}
					valor={money.format(pricedCount > 0 ? total / pricedCount : 0)}
				/>
				<StatFigure
					titulo={t("La más cara")}
					valor={more && unitPrice(more) != null ? money.format(unitPrice(more) ?? 0) : "—"}
					nota={more?.name}
				/>
				<StatFigure
					titulo={t("Sin precio")}
					valor={String(without)}
					nota={t("copias sin precio en {m}", { m: currency.toUpperCase() })}
				/>
			</div>
			<p className="text-[11px] text-muted-foreground">
				{t(
					"Precios de Scryfall (Cardmarket en euros, TCGplayer en dólares) de la impresión elegida, sin foil. Se actualizan una vez al día.",
				)}
			</p>
			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock titulo={t("Por tipo")}>
					<FriendList
						formato={(n) => money.format(n)}
						ancho="6.5rem"
						filas={pr.byType
							.map((p) => ({
								k: p.key,
								n: currency === "eur" ? p.eur : p.usd,
								txt: t(TYPES[p.key]?.nombre ?? p.key),
								clase: TYPES[p.key]?.clase,
							}))
							.sort((a, b) => b.n - a.n)}
					/>
				</FilterBlock>
				<FilterBlock titulo={t("Copias por precio (euros)")}>
					<FriendList
						ancho="5rem"
						filas={pr.buckets.map((b) => ({ k: b.key, n: b.count, txt: `${b.key} €` }))}
					/>
				</FilterBlock>
			</div>
			<FilterBlock
				titulo={t("Cartas, de la más cara a la más barata")}
				extra={
					cards.length > FIRST_COUNT && (
						<Button size="xs" variant="ghost" onClick={() => setShowAll((v) => !v)}>
							{all ? t("Ver menos") : t("Ver todas ({n})", { n: cards.length })}
						</Button>
					)
				}
			>
				<table className="w-full text-xs">
					<thead>
						<tr className="text-[10px] text-muted-foreground uppercase">
							<th className="w-8 py-1 text-right font-semibold">#</th>
							<th className="py-1 pl-2.5 text-left font-semibold">{t("Carta")}</th>
							<th className="py-1 text-right font-semibold">{t("Unidad")}</th>
							<th className="py-1 text-right font-semibold">{t("Total")}</th>
							<th className="w-8" />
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
									<td className="py-0.5 text-right">
										<WithTooltip content={t("Seleccionar en el deck")}>
											<Button
												size="icon-xs"
												variant="ghost"
												aria-label={t("Seleccionar en el deck")}
												// táctil: sin ratón no hay «hover» de fila; el botón se ve siempre.
												className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 [[data-tactil]_&]:opacity-100"
												onClick={() =>
													selectInDeck(
														c.ids,
														t("{n} cartas seleccionadas: {f}", { n: c.ids.length, f: c.name }),
													)
												}
											>
												<Icon icon="lucide:mouse-pointer-click" />
											</Button>
										</WithTooltip>
									</td>
								</tr>
							);
						})}
					</tbody>
				</table>
			</FilterBlock>
		</div>
	);
}
