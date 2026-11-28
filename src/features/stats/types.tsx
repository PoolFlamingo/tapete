import type { DeckStats } from "@/bindings/DeckStats";
import { useLang } from "@/components/language-provider";
import { BarChart } from "@/components/ui/bar-chart";
import { localeOf } from "@/lib/languages";
import { FilterBlock, FriendList, StatFigure } from "./parts";
import { RARITIES, SUPERTYPES, TYPES } from "./texts";

/** Tipos, subtipos, habilidades, criaturas, rareza y sets. */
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
				<FilterBlock titulo={t("Tipos")}>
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
				<FilterBlock titulo={t("Rareza")}>
					<FriendList
						filas={s.rarity.map((r) => ({
							k: r.key,
							n: r.count,
							txt: t(RARITIES[r.key] ?? r.key),
						}))}
					/>
				</FilterBlock>
			</div>

			<FilterBlock titulo={t("Criaturas")}>
				<div className="grid grid-cols-3 gap-2.5">
					<StatFigure titulo={t("Criaturas")} valor={String(s.creatures.count)} />
					<StatFigure
						titulo={t("Fuerza media")}
						valor={s.creatures.averagePower?.toFixed(2) ?? "—"}
					/>
					<StatFigure
						titulo={t("Resistencia media")}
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
							detalle: t("{n} criaturas de fuerza {f}", { n, f: i === 7 ? "7+" : i }),
						}))}
					/>
				)}
			</FilterBlock>

			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock titulo={t("Subtipos")}>
					<FriendList
						ancho="8rem"
						filas={s.subtypes.map((r) => ({ k: r.key, n: r.count, txt: r.key }))}
						vacio={t("Ninguno.")}
					/>
				</FilterBlock>
				<FilterBlock titulo={t("Habilidades")}>
					<FriendList
						ancho="8rem"
						filas={s.keywords.map((r) => ({ k: r.key, n: r.count, txt: r.key }))}
						vacio={t("Ninguna.")}
					/>
				</FilterBlock>
			</div>

			<FilterBlock
				titulo={t("Sets")}
				extra={
					<span className="text-[11px] text-muted-foreground">
						{t("{n} sets · de {a} a {b}", {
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
