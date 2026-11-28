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

/** Lo que salta a la vista: cifras, la curva, los colores y los avisos. */
export function Overview({ s, moneda: currency }: { s: DeckStats; moneda: Currency }) {
	const { t, lang } = useLang();
	const [view, setView] = useState<"tipo" | "permanentes">("tipo");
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
			<div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-6">
				<StatFigure
					titulo={t("Cartas")}
					valor={String(s.deckSize)}
					nota={
						s.tokens
							? t("{n} sin tierras · {t} tokens", { n: s.nonlands, t: s.tokens })
							: t("{n} sin tierras", { n: s.nonlands })
					}
				/>
				<StatFigure
					titulo={t("Tierras")}
					valor={String(s.lands)}
					nota={t("{p} % · recomendadas ~{r}", {
						p: landPct,
						r: Math.round(s.recommendedLands),
					})}
					ayuda={t(
						"Recomendación de la fórmula de Frank Karsten para esta curva: {r} tierras (descuenta {b} cartas baratas de rampa o robo).",
						{ r: Math.round(s.recommendedLands * 10) / 10, b: s.cheapRampDraw },
					)}
				/>
				<StatFigure
					titulo={t("Coste medio")}
					valor={s.averageCmc.toFixed(2)}
					nota={t("con tierras {c} · mediana {m}", {
						c: Math.round(s.averageCmcWithLands * 100) / 100,
						m: s.medianCmc,
					})}
				/>
				<StatFigure
					titulo={t("Valor de maná")}
					valor={String(Math.round(s.totalManaValue))}
					nota={t("suma de costes sin tierras")}
				/>
				<StatFigure
					titulo={t("Precio estimado")}
					valor={money.format(total)}
					nota={unpriced ? t("{n} sin precio", { n: unpriced }) : t("todas con precio")}
				/>
				{s.bracket ? (
					<StatFigure
						titulo={t("Bracket (estimado)")}
						valor={String(s.bracket.level)}
						nota={`${t(BRACKETS[s.bracket.level]?.nombre ?? "")} · ${t("{n} Game Changers", {
							n: s.bracket.gameChangers.length,
						})}`}
						ayuda={t(BRACKETS[s.bracket.level]?.ayuda ?? "")}
					/>
				) : (
					<StatFigure
						titulo={t("Probabilidad de 2-4 tierras")}
						valor={`${Math.round(
							(s.probability.openingLands.slice(2, 5).reduce((a, b) => a + b, 0) || 0) * 100,
						)} %`}
						nota={t("en la mano inicial")}
					/>
				)}
			</div>

			{s.setAside.copias > 0 && (
				<p className="flex items-center gap-1.5 rounded-lg border bg-muted/40 p-2.5 text-xs text-muted-foreground">
					<Icon icon="lucide:tag" className="size-3.5 shrink-0" />
					{t("{n} copias que hacen de ficha (no cuentan aquí).", { n: s.setAside.copias })}
				</p>
			)}
			{s.setAside.variantes + s.setAside.opcionales + s.setAside.banquillo > 0 && (
				<p className="flex items-center gap-1.5 rounded-lg border bg-muted/40 p-2.5 text-xs text-muted-foreground">
					<Icon icon="lucide:tag" className="size-3.5 shrink-0" />
					{t(
						"Aparte, por su marca (no cuentan aquí): {v} variantes de diseño, {o} opcionales y {b} en el banquillo.",
						{
							v: s.setAside.variantes,
							o: s.setAside.opcionales,
							b: s.setAside.banquillo,
						},
					)}
				</p>
			)}

			{(s.unknown > 0 || s.problems.length > 0) && (
				<div className="flex flex-col gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/5 p-2.5">
					{s.unknown > 0 && (
						<CardList
							titulo={t("Sin datos de Scryfall (propias sin vincular): no cuentan")}
							cartas={s.unknownCards}
							clase="bg-amber-500"
						/>
					)}
					{s.problems.map((p) =>
						p.code === "copies" ? (
							<CardList
								key={p.code}
								titulo={t("Más de {n} copias", { n: p.expected ?? 0 })}
								cartas={p.cards}
								clase="bg-destructive"
							/>
						) : (
							<p key={p.code} className="flex items-center gap-1.5 text-xs">
								<Icon icon="lucide:alert-triangle" className="size-3.5 text-amber-600" />
								{t("El mazo tiene {a} cartas y se esperan {e}.", {
									a: p.actual ?? 0,
									e: p.expected ?? 0,
								})}
							</p>
						),
					)}
				</div>
			)}

			<FilterBlock
				titulo={t("Curva de maná (sin tierras)")}
				extra={
					<ToggleGroup
						type="single"
						variant="outline"
						size="sm"
						value={view}
						onValueChange={(v) => v && setView(v as typeof view)}
					>
						<ToggleGroupItem value="tipo" className="h-6 px-2 text-[11px]">
							{t("Por tipo")}
						</ToggleGroupItem>
						<ToggleGroupItem value="permanentes" className="h-6 px-2 text-[11px]">
							{t("Permanentes y hechizos")}
						</ToggleGroupItem>
					</ToggleGroup>
				}
			>
				<StackedChart
					alto="h-48"
					datos={s.curve.map((c) => {
						const label = c.cmc === 7 ? "7+" : String(c.cmc);
						const parts =
							view === "tipo"
								? c.byType.map((b) => ({
										clave: b.key,
										valor: b.count,
										clase: TYPES[b.key]?.clase ?? "bg-primary",
									}))
								: [
										{ clave: "p", valor: c.permanents, clase: "bg-primary" },
										{ clave: "h", valor: c.spells, clase: "bg-sky-400" },
									];
						return {
							clave: String(c.cmc),
							etiqueta: label,
							partes: parts,
							detalle: (
								<div className="flex flex-col gap-0.5">
									<b>{t("{n} cartas de coste {c}", { n: c.total, c: label })}</b>
									{parts
										.filter((p) => p.valor > 0)
										.map((p) => (
											<span key={p.clave}>
												{p.valor} ·{" "}
												{view === "tipo"
													? t(TYPES[p.clave]?.nombre ?? p.clave)
													: p.clave === "p"
														? t("permanentes")
														: t("instantáneos y conjuros")}
											</span>
										))}
								</div>
							),
						};
					})}
				/>
				<StackedLegend
					elementos={
						view === "tipo"
							? present.map((k) => ({
									clave: k,
									etiqueta: t(TYPES[k]?.nombre ?? k),
									clase: TYPES[k]?.clase ?? "bg-primary",
								}))
							: [
									{ clave: "p", etiqueta: t("Permanentes"), clase: "bg-primary" },
									{ clave: "h", etiqueta: t("Instantáneos y conjuros"), clase: "bg-sky-400" },
								]
					}
				/>
			</FilterBlock>

			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock titulo={t("Colores")}>
					<div className="flex flex-wrap gap-1.5">
						{s.colors.map((c) => (
							<WithTooltip
								key={c.color}
								content={t("{c}: {n} cartas, {p} símbolos de maná", {
									c: t(COLORS[c.color]?.nombre ?? c.color),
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
										{t("{c}: {n} cartas, {p} símbolos de maná", {
											c: t(COLORS[c.color]?.nombre ?? c.color),
											n: c.cards,
											p: c.pips,
										})}
									</span>
								))}
							</span>
						</TouchHelp>
					</div>
					<p className="text-[11px] text-muted-foreground">
						{t("Identidad de color: {c}", {
							c: s.colorIdentity.length ? s.colorIdentity.join("") : t("incolora"),
						})}
						{s.xSpells > 0 && ` · ${t("{n} con X en el coste", { n: s.xSpells })}`}
					</p>
				</FilterBlock>
				<FilterBlock titulo={t("Tokens que usa el deck")}>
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
						<p className="text-[11px] text-muted-foreground">{t("Ninguno en el deck.")}</p>
					)}
				</FilterBlock>
			</div>
		</div>
	);
}
