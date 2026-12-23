import { useState } from "react";
import type { DeckStats } from "@/bindings/DeckStats";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TouchHelp } from "@/components/touch-help";
import { StackedChart, StackedLegend } from "@/components/ui/stacked-chart";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { CardList, FilterBlock, StatFigure } from "./parts";
import { BRACKETS, COLORS, type Currency, currencyFormat, TYPES } from "./texts";

/** What stands out: figures, the curve, the colors and the warnings. */
export function Overview({
	s,
	coin: currency,
	onBracket,
}: {
	s: DeckStats;
	coin: Currency;
	/** Goes to the bracket's tab. */
	onBracket: () => void;
}) {
	const { t, lang } = useLang();
	const [view, setView] = useState<"type" | "permanents">("type");
	const money = currencyFormat(lang, currency);
	const total = currency === "eur" ? s.prices.totalEur : s.prices.totalUsd;
	const unpriced = currency === "eur" ? s.prices.withoutEur : s.prices.withoutUsd;
	const curveTypes = s.curve[0]?.byType.map((b) => b.key) ?? [];
	const present = curveTypes.filter((k) =>
		s.curve.some((c) => (c.byType.find((b) => b.key === k)?.count ?? 0) > 0),
	);
	const landPct = s.deckSize ? Math.round((s.lands / s.deckSize) * 100) : 0;

	return (
		<div className="flex flex-col gap-2.5">
			{s.unreleased.length > 0 && (
				<p className="flex items-start gap-1.5 rounded-md bg-muted/40 p-2 text-[11px] text-muted-foreground">
					<Icon icon="game-icons:erlenmeyer" className="mt-0.5 size-3.5 shrink-0" />
					{t(
						"Experimental cards count with the data you gave them, without a price or legality: {names}",
						{ names: s.unreleased.slice(0, 12).join(", ") },
					)}
				</p>
			)}
			<div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-6">
				<StatFigure
					title={t("Cards")}
					value={String(s.deckSize)}
					note={
						s.tokens
							? t("{n} non-land · {t} tokens", { n: s.nonlands, t: s.tokens })
							: t("{n} non-land", { n: s.nonlands })
					}
				/>
				<StatFigure
					title={t("Lands")}
					value={String(s.lands)}
					note={t("{p} % · recommended ~{r}", {
						p: landPct,
						r: Math.round(s.recommendedLands),
					})}
					help={t(
						"Frank Karsten's formula for this curve recommends {r} lands (it subtracts {b} cheap ramp or draw cards).",
						{ r: Math.round(s.recommendedLands * 10) / 10, b: s.cheapRampDraw },
					)}
				/>
				<StatFigure
					title={t("Average cost")}
					value={s.averageCmc.toFixed(2)}
					note={t("with lands {c} · median {m}", {
						c: Math.round(s.averageCmcWithLands * 100) / 100,
						m: s.medianCmc,
					})}
				/>
				<StatFigure
					title={t("Mana value")}
					value={String(Math.round(s.totalManaValue))}
					note={t("sum of non-land costs")}
				/>
				<StatFigure
					title={t("Estimated price")}
					value={money.format(total)}
					note={unpriced ? t("{n} without a price", { n: unpriced }) : t("all priced")}
				/>
				{s.bracket ? (
					<button type="button" className="text-left" onClick={onBracket}>
						<StatFigure
							title={t("Bracket")}
							value={String(s.bracket.level)}
							note={`${BRACKETS[s.bracket.level]?.name ?? ""} · ${
								s.bracket.combosState === "unchecked"
									? t("combos not checked")
									: t("{n} Game Changers", { n: s.bracket.gameChangers.length })
							}`}
							className="transition-colors hover:border-primary"
						/>
					</button>
				) : (
					<StatFigure
						title={t("Chance of 2-4 lands")}
						value={`${Math.round(
							(s.probability.openingLands.slice(2, 5).reduce((a, b) => a + b, 0) || 0) * 100,
						)} %`}
						note={t("in the opening hand")}
					/>
				)}
			</div>

			{s.setAside.copies > 0 && (
				<p className="flex items-center gap-1.5 rounded-lg border bg-muted/40 p-2.5 text-xs text-muted-foreground">
					<Icon icon="lucide:tag" className="size-3.5 shrink-0" />
					{t("{n} copies that act as tokens (not counted here).", { n: s.setAside.copies })}
				</p>
			)}
			{s.setAside.variants + s.setAside.optionalOnes + s.setAside.sideboard > 0 && (
				<p className="flex items-center gap-1.5 rounded-lg border bg-muted/40 p-2.5 text-xs text-muted-foreground">
					<Icon icon="lucide:tag" className="size-3.5 shrink-0" />
					{t(
						"Set aside by their mark (not counted here): {variants} design variants, {optional} optional and {sideboard} in the sideboard.",
						{
							variants: s.setAside.variants,
							optional: s.setAside.optionalOnes,
							sideboard: s.setAside.sideboard,
						},
					)}
				</p>
			)}

			{(s.unknown > 0 || s.problems.length > 0) && (
				<div className="flex flex-col gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/5 p-2.5">
					{s.unknown > 0 && (
						<CardList
							title={t("No Scryfall data (unlinked custom cards): not counted")}
							cards={s.unknownCards}
							className="bg-amber-500"
						/>
					)}
					{s.problems.map((p) =>
						p.code === "copies" ? (
							<CardList
								key={p.code}
								title={t("More than {n} copies", { n: p.expected ?? 0 })}
								cards={p.cards}
								className="bg-destructive"
							/>
						) : (
							<p key={p.code} className="flex items-center gap-1.5 text-xs">
								<Icon icon="lucide:alert-triangle" className="size-3.5 text-amber-600" />
								{t("The deck has {a} cards and {e} are expected.", {
									a: p.current ?? 0,
									e: p.expected ?? 0,
								})}
							</p>
						),
					)}
				</div>
			)}

			<FilterBlock
				title={t("Mana curve (without lands)")}
				extra={
					<ToggleGroup
						type="single"
						variant="outline"
						size="sm"
						value={view}
						onValueChange={(v) => v && setView(v as typeof view)}
					>
						<ToggleGroupItem value="type" className="h-6 px-2 text-[11px]">
							{t("By type")}
						</ToggleGroupItem>
						<ToggleGroupItem value="permanents" className="h-6 px-2 text-[11px]">
							{t("Permanents and spells")}
						</ToggleGroupItem>
					</ToggleGroup>
				}
			>
				<StackedChart
					height="h-48"
					data={s.curve.map((c) => {
						const label = c.cmc === 7 ? "7+" : String(c.cmc);
						const parts =
							view === "type"
								? c.byType.map((b) => ({
										key: b.key,
										value: b.count,
										className: TYPES[b.key]?.className ?? "bg-primary",
									}))
								: [
										{ key: "p", value: c.permanents, className: "bg-primary" },
										{ key: "h", value: c.spells, className: "bg-sky-400" },
									];
						return {
							key: String(c.cmc),
							label: label,
							parts,
							detail: (
								<div className="flex flex-col gap-0.5">
									<b>{t("{n} cards costing {c}", { n: c.total, c: label })}</b>
									{parts
										.filter((p) => p.value > 0)
										.map((p) => (
											<span key={p.key}>
												{p.value} ·{" "}
												{view === "type"
													? t(TYPES[p.key]?.name ?? p.key)
													: p.key === "p"
														? t("permanents")
														: t("instants and sorceries")}
											</span>
										))}
								</div>
							),
						};
					})}
				/>
				<StackedLegend
					items={
						view === "type"
							? present.map((k) => ({
									key: k,
									label: t(TYPES[k]?.name ?? k),
									className: TYPES[k]?.className ?? "bg-primary",
								}))
							: [
									{ key: "p", label: t("Permanents"), className: "bg-primary" },
									{ key: "h", label: t("Instants and sorceries"), className: "bg-sky-400" },
								]
					}
				/>
			</FilterBlock>

			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock title={t("Colours")}>
					<div className="flex flex-wrap gap-1.5">
						{s.colors.map((c) => (
							<WithTooltip
								key={c.color}
								content={t("{c}: {n} cards, {p} mana symbols", {
									c: t(COLORS[c.color]?.name ?? c.color),
									n: c.cards,
									p: c.pips,
								})}
							>
								<span
									className={cn(
										"flex min-w-12 items-center justify-between gap-2 rounded-md px-2 py-1 font-mono text-xs",
										COLORS[c.color]?.chip,
										c.cards === 0 && c.pips === 0 && "opacity-30",
									)}
								>
									<b>{c.color}</b>
									{c.cards}
								</span>
							</WithTooltip>
						))}
						<TouchHelp>
							<span className="flex flex-col gap-0.5">
								{s.colors.map((c) => (
									<span key={c.color}>
										{t("{c}: {n} cards, {p} mana symbols", {
											c: t(COLORS[c.color]?.name ?? c.color),
											n: c.cards,
											p: c.pips,
										})}
									</span>
								))}
							</span>
						</TouchHelp>
					</div>
					<p className="text-[11px] text-muted-foreground">
						{t("Colour identity: {c}", {
							c: s.colorIdentity.length ? s.colorIdentity.join("") : t("colourless"),
						})}
						{s.xSpells > 0 && ` · ${t("{n} with X in the cost", { n: s.xSpells })}`}
					</p>
				</FilterBlock>
				<FilterBlock title={t("Tokens the deck uses")}>
					{s.tokenCards.length ? (
						<ul className="flex flex-col gap-0.5 text-xs">
							{s.tokenCards.map((c) => (
								<li key={c.name} className="flex gap-1.5">
									<span className="w-5 text-right font-mono text-[11px] text-muted-foreground tabular-nums">
										{c.count}
									</span>
									<span className="truncate">{c.name}</span>
								</li>
							))}
						</ul>
					) : (
						<p className="text-[11px] text-muted-foreground">{t("None in the deck.")}</p>
					)}
				</FilterBlock>
			</div>
		</div>
	);
}
