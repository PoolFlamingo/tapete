import { useState } from "react";
import type { CardUniqueness } from "@/bindings/CardUniqueness";
import type { ColorMode } from "@/bindings/ColorMode";
import type { CostComparator } from "@/bindings/CostComparator";
import { NumberField, SelectField, type SelectOption } from "@/components/fields";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useFilterLanguages } from "@/features/variants/filters";
import { cn } from "@/lib/utils";
import { useSearch } from "@/stores/search-store";
import { ManaSymbol } from "./mana-symbols";
import { countFilters } from "./query";

const COLORS = [
	{ id: "w", symbol: "W", name: "White" },
	{ id: "u", symbol: "U", name: "Blue" },
	{ id: "b", symbol: "B", name: "Black" },
	{ id: "r", symbol: "R", name: "Red" },
	{ id: "g", symbol: "G", name: "Green" },
	{ id: "c", symbol: "C", name: "Colourless" },
];

/** The search rarities, with their on-screen name. */
export const RARITIES = [
	{ id: "common", name: "Common" },
	{ id: "uncommon", name: "Uncommon" },
	{ id: "rare", name: "Rare" },
	{ id: "mythic", name: "Mythic" },
];

/** Proper names of the formats: not translated. */
export const FORMATS: Record<string, string> = {
	standard: "Standard",
	pioneer: "Pioneer",
	modern: "Modern",
	legacy: "Legacy",
	vintage: "Vintage",
	commander: "Commander",
	oathbreaker: "Oathbreaker",
	brawl: "Brawl",
	historic: "Historic",
	pauper: "Pauper",
};

/** What is removed and what is added on pressing a value of a list of chosen ones. */
function toggleValue(list: string[], value: string): string[] {
	return list.includes(value) ? list.filter((x) => x !== value) : [...list, value];
}

/**
 * What can be refined in a search: in the side panel or in a sheet, depending on the form factor.
 */
export function FiltersPanel() {
	const { t } = useLang();
	const f = useSearch((s) => s.filters);
	const update = useSearch((s) => s.set);
	const languages = useFilterLanguages();
	const [comparisonWithoutCost, setComparisonWithoutCost] = useState<CostComparator>("equal");

	const modes: SelectOption<ColorMode>[] = [
		{ value: "includes", label: t("Includes these colours") },
		{ value: "exactly", label: t("Exactly these colours") },
		{ value: "identity", label: t("Colour identity within these") },
	];
	const types: SelectOption<string>[] = [
		{ value: "todos", label: t("All types") },
		{ value: "creature", label: t("Creatures") },
		{ value: "instant", label: t("Instants") },
		{ value: "sorcery", label: t("Sorceries") },
		{ value: "artifact", label: t("Artifacts") },
		{ value: "enchantment", label: t("Enchantments") },
		{ value: "planeswalker", label: t("Planeswalkers") },
		{ value: "battle", label: t("Battles") },
		{ value: "land", label: t("Lands") },
	];
	const formats: SelectOption<string>[] = [
		{ value: "todos", label: t("Any format") },
		...Object.entries(FORMATS).map(([value, label]) => ({ value: value, label: label })),
	];
	const comparisons: SelectOption<CostComparator>[] = [
		{ value: "equal", label: "=" },
		{ value: "minimum", label: "≥" },
		{ value: "maximum", label: "≤" },
	];
	const uniqueModes: SelectOption<CardUniqueness>[] = [
		{ value: "cards", label: t("One per card") },
		{ value: "art", label: t("One per artwork") },
		{ value: "printings", label: t("All printings") },
	];

	return (
		<div className="flex flex-col gap-4">
			<FilterGroup title={t("Colours")}>
				<div className="flex flex-wrap gap-1">
					{COLORS.map((c) => {
						const isPicked = f.colors.includes(c.id);
						return (
							<Button
								key={c.id}
								size="icon-sm"
								variant={isPicked ? "secondary" : "ghost"}
								aria-label={t(c.name)}
								aria-pressed={isPicked}
								className={cn("text-base", isPicked && "ring-2 ring-primary")}
								onClick={() => update({ colors: toggleValue(f.colors, c.id) })}
							>
								<ManaSymbol symbol={c.symbol} />
							</Button>
						);
					})}
				</div>
				<SelectField
					value={f.colorMode}
					options={modes}
					onChange={(colorMode) => update({ colorMode: colorMode })}
					width="w-full"
					ariaLabel={t("Colours")}
				/>
			</FilterGroup>
			<FilterGroup title={t("Type")}>
				<SelectField
					value={f.kind ?? "todos"}
					options={types}
					onChange={(v) => update({ kind: v === "todos" ? null : v })}
					width="w-full"
					ariaLabel={t("Type")}
				/>
			</FilterGroup>
			<FilterGroup title={t("Rarity")}>
				<div className="flex flex-wrap gap-1">
					{RARITIES.map((r) => {
						const isSet = f.rarities.includes(r.id);
						return (
							<Button
								key={r.id}
								size="xs"
								variant={isSet ? "default" : "outline"}
								aria-pressed={isSet}
								onClick={() => update({ rarities: toggleValue(f.rarities, r.id) })}
							>
								{t(r.name)}
							</Button>
						);
					})}
				</div>
			</FilterGroup>
			<FilterGroup title={t("Legal in")}>
				<SelectField
					value={f.format ?? "todos"}
					options={formats}
					onChange={(v) => update({ format: v === "todos" ? null : v })}
					width="w-full"
					ariaLabel={t("Legal in")}
				/>
			</FilterGroup>
			<FilterGroup title={t("Mana cost")}>
				<div className="flex items-center gap-1.5">
					<SelectField
						value={f.cost?.comparator ?? comparisonWithoutCost}
						options={comparisons}
						onChange={(comparison) => {
							// Without a number there is no filter: the comparator waits for the first one typed.
							setComparisonWithoutCost(comparison);
							if (f.cost) update({ cost: { ...f.cost, comparator: comparison } });
						}}
						width="w-16"
						ariaLabel={t("Compare the cost")}
					/>
					<NumberField
						value={f.cost?.value ?? null}
						onChange={(v) =>
							update({
								cost:
									v === null
										? null
										: {
												comparator: f.cost?.comparator ?? comparisonWithoutCost,
												value: Math.max(0, Math.round(v)),
											},
							})
						}
						min={0}
						max={20}
						step={1}
						width="w-20"
						emptyIsNull
						ariaLabel={t("Mana cost")}
					/>
				</div>
			</FilterGroup>
			<FilterGroup title={t("Set code")}>
				<Input
					value={f.set ?? ""}
					onChange={(e) => update({ set: e.target.value || null })}
					placeholder="MH3"
					aria-label={t("Set code")}
					autoCapitalize="characters"
					autoCorrect="off"
					spellCheck={false}
					className="h-7 text-xs uppercase placeholder:normal-case"
				/>
			</FilterGroup>
			<FilterGroup title={t("Language")}>
				<SelectField
					value={f.language ?? "any"}
					options={languages}
					onChange={(v) => update({ language: v === "any" ? null : v })}
					width="w-full"
					ariaLabel={t("Language")}
				/>
			</FilterGroup>
			<FilterGroup title={t("Results")}>
				<SelectField
					value={f.uniqueness}
					options={uniqueModes}
					onChange={(v) => update({ uniqueness: v })}
					width="w-full"
					ariaLabel={t("Results")}
				/>
			</FilterGroup>
			{countFilters(f) > 0 && (
				<Button size="sm" variant="outline" onClick={() => useSearch.getState().removeFilters()}>
					{t("Clear filters")}
				</Button>
			)}
		</div>
	);
}

function FilterGroup({ title, children }: { title: string; children: React.ReactNode }) {
	return (
		<div className="flex flex-col gap-1.5">
			<span className="text-[11px] font-semibold text-muted-foreground">{title}</span>
			{children}
		</div>
	);
}
