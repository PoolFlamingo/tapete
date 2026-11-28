import type { DeckStats } from "@/bindings/DeckStats";
import { useLang } from "@/components/language-provider";
import { BarChart } from "@/components/ui/bar-chart";
import { localeOf } from "@/lib/languages";
import { FilterBlock, FriendList, StatFigure } from "./parts";
import { RARITIES, SUPERTYPES, TYPES } from "./texts";

/** Types, subtypes, abilities, creatures, rarity and sets. */
export function TypesTab({ s }: { s: DeckStats }) {
	const { t, lang } = useLang();
	const formatDate = (f: string | null) =>
		f
			? new Date(f).toLocaleDateString(localeOf(lang), {
					year: "numeric",
					month: "short",
				})
			: "—";
	return (
		<div className="flex flex-col gap-2.5">
			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock titulo={t("Types")}>
					<FriendList
						filas={s.types.map((r) => ({
							k: r.key,
							n: r.count,
							txt: t(TYPES[r.key]?.nombre ?? r.key),
							clase: TYPES[r.key]?.clase,
						}))}
					/>
					{s.supertypes.length > 0 && (
						<p className="text-[11px] text-muted-foreground">
							{s.supertypes.map((r) => `${t(SUPERTYPES[r.key] ?? r.key)}: ${r.count}`).join(" · ")}
						</p>
					)}
				</FilterBlock>
				<FilterBlock titulo={t("Rarity")}>
					<FriendList
						filas={s.rarity.map((r) => ({
							k: r.key,
							n: r.count,
							txt: t(RARITIES[r.key] ?? r.key),
						}))}
					/>
				</FilterBlock>
			</div>

			<FilterBlock titulo={t("Creatures")}>
				<div className="grid grid-cols-3 gap-2.5">
					<StatFigure titulo={t("Creatures")} valor={String(s.creatures.count)} />
					<StatFigure
						titulo={t("Average power")}
						valor={s.creatures.averagePower?.toFixed(2) ?? "—"}
					/>
					<StatFigure
						titulo={t("Average toughness")}
						valor={s.creatures.averageToughness?.toFixed(2) ?? "—"}
					/>
				</div>
				{s.creatures.count > 0 && (
					<BarChart
						alto="h-28"
						enteros={1}
						destacarUltimo={false}
						formatearValor={(v) => String(Math.round(v))}
						datos={s.creatures.power.map((n, i) => ({
							clave: String(i),
							etiqueta: i === 7 ? "7+" : String(i),
							valor: n,
							detalle: t("{n} creatures with power {f}", { n, f: i === 7 ? "7+" : i }),
						}))}
					/>
				)}
			</FilterBlock>

			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock titulo={t("Subtypes")}>
					<FriendList
						ancho="8rem"
						filas={s.subtypes.map((r) => ({ k: r.key, n: r.count, txt: r.key }))}
						vacio={t("None.")}
					/>
				</FilterBlock>
				<FilterBlock titulo={t("Keywords")}>
					<FriendList
						ancho="8rem"
						filas={s.keywords.map((r) => ({ k: r.key, n: r.count, txt: r.key }))}
						vacio={t("None.##feminine")}
					/>
				</FilterBlock>
			</div>

			<FilterBlock
				titulo={t("Sets")}
				extra={
					<span className="text-[11px] text-muted-foreground">
						{t("{n} sets · from {a} to {b}", {
							n: s.sets.length,
							a: formatDate(s.oldest),
							b: formatDate(s.newest),
						})}
					</span>
				}
			>
				<FriendList
					ancho="14rem"
					filas={s.sets.map((r) => ({
						k: r.code,
						n: r.count,
						txt: `${r.code.toUpperCase()} · ${r.name}`,
					}))}
				/>
			</FilterBlock>
		</div>
	);
}
