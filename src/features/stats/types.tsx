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
				<FilterBlock title={t("Types")}>
					<FriendList
						rows={s.types.map((r) => ({
							k: r.key,
							n: r.count,
							txt: t(TYPES[r.key]?.name ?? r.key),
							className: TYPES[r.key]?.className,
						}))}
					/>
					{s.supertypes.length > 0 && (
						<p className="text-[11px] text-muted-foreground">
							{s.supertypes.map((r) => `${t(SUPERTYPES[r.key] ?? r.key)}: ${r.count}`).join(" · ")}
						</p>
					)}
				</FilterBlock>
				<FilterBlock title={t("Rarity")}>
					<FriendList
						rows={s.rarity.map((r) => ({
							k: r.key,
							n: r.count,
							txt: t(RARITIES[r.key] ?? r.key),
						}))}
					/>
				</FilterBlock>
			</div>

			<FilterBlock title={t("Creatures")}>
				<div className="grid grid-cols-3 gap-2.5">
					<StatFigure title={t("Creatures")} value={String(s.creatures.count)} />
					<StatFigure
						title={t("Average power")}
						value={s.creatures.averagePower?.toFixed(2) ?? "—"}
					/>
					<StatFigure
						title={t("Average toughness")}
						value={s.creatures.averageToughness?.toFixed(2) ?? "—"}
					/>
				</div>
				{s.creatures.count > 0 && (
					<BarChart
						height="h-28"
						wholeSteps={1}
						highlightLast={false}
						formatValue={(v) => String(Math.round(v))}
						data={s.creatures.power.map((n, i) => ({
							key: String(i),
							label: i === 7 ? "7+" : String(i),
							value: n,
							detail: t("{n} creatures with power {power}", { n, power: i === 7 ? "7+" : i }),
						}))}
					/>
				)}
			</FilterBlock>

			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock title={t("Subtypes")}>
					<FriendList
						width="8rem"
						rows={s.subtypes.map((r) => ({ k: r.key, n: r.count, txt: r.key }))}
						empty={t("None.")}
					/>
				</FilterBlock>
				<FilterBlock title={t("Keywords")}>
					<FriendList
						width="8rem"
						rows={s.keywords.map((r) => ({ k: r.key, n: r.count, txt: r.key }))}
						empty={t("None.##feminine")}
					/>
				</FilterBlock>
			</div>

			<FilterBlock
				title={t("Sets")}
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
					width="14rem"
					rows={s.sets.map((r) => ({
						k: r.code,
						n: r.count,
						txt: `${r.code.toUpperCase()} · ${r.name}`,
					}))}
				/>
			</FilterBlock>
		</div>
	);
}
