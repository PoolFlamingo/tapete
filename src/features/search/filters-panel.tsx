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
	{ id: "w", simbolo: "W", nombre: "White" },
	{ id: "u", simbolo: "U", nombre: "Blue" },
	{ id: "b", simbolo: "B", nombre: "Black" },
	{ id: "r", simbolo: "R", nombre: "Red" },
	{ id: "g", simbolo: "G", nombre: "Green" },
	{ id: "c", simbolo: "C", nombre: "Colourless" },
];

/** The search rarities, with their on-screen name. */
export const RARITIES = [
	{ id: "common", nombre: "Common" },
	{ id: "uncommon", nombre: "Uncommon" },
	{ id: "rare", nombre: "Rare" },
	{ id: "mythic", nombre: "Mythic" },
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
	const f = useSearch((s) => s.filtros);
	const update = useSearch((s) => s.poner);
	const languages = useFilterLanguages();
	const [comparisonWithoutCost, setComparisonWithoutCost] = useState<CostComparator>("igual");

	const modes: SelectOption<ColorMode>[] = [
		{ valor: "incluye", etiqueta: t("Includes these colours") },
		{ valor: "exactos", etiqueta: t("Exactly these colours") },
		{ valor: "identidad", etiqueta: t("Colour identity within these") },
	];
	const types: SelectOption<string>[] = [
		{ valor: "todos", etiqueta: t("All types") },
		{ valor: "creature", etiqueta: t("Creatures") },
		{ valor: "instant", etiqueta: t("Instants") },
		{ valor: "sorcery", etiqueta: t("Sorceries") },
		{ valor: "artifact", etiqueta: t("Artifacts") },
		{ valor: "enchantment", etiqueta: t("Enchantments") },
		{ valor: "planeswalker", etiqueta: t("Planeswalkers") },
		{ valor: "battle", etiqueta: t("Battles") },
		{ valor: "land", etiqueta: t("Lands") },
	];
	const formats: SelectOption<string>[] = [
		{ valor: "todos", etiqueta: t("Any format") },
		...Object.entries(FORMATS).map(([value, label]) => ({ valor: value, etiqueta: label })),
	];
	const comparisons: SelectOption<CostComparator>[] = [
		{ valor: "igual", etiqueta: "=" },
		{ valor: "minimo", etiqueta: "≥" },
		{ valor: "maximo", etiqueta: "≤" },
	];
	const uniqueModes: SelectOption<CardUniqueness>[] = [
		{ valor: "cartas", etiqueta: t("One per card") },
		{ valor: "arte", etiqueta: t("One per artwork") },
		{ valor: "impresiones", etiqueta: t("All printings") },
	];

	return (
		<div className="flex flex-col gap-4">
			<FilterGroup titulo={t("Colours")}>
				<div className="flex flex-wrap gap-1">
					{COLORS.map((c) => {
						const isPicked = f.colores.includes(c.id);
						return (
							<Button
								key={c.id}
								size="icon-sm"
								variant={isPicked ? "secondary" : "ghost"}
								aria-label={t(c.nombre)}
								aria-pressed={isPicked}
								className={cn("text-base", isPicked && "ring-2 ring-primary")}
								onClick={() => update({ colores: toggleValue(f.colores, c.id) })}
							>
								<ManaSymbol simbolo={c.simbolo} />
							</Button>
						);
					})}
				</div>
				<SelectField
					valor={f.modoColores}
					opciones={modes}
					onChange={(colorMode) => update({ modoColores: colorMode })}
					ancho="w-full"
					ariaLabel={t("Colours")}
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Type")}>
				<SelectField
					valor={f.tipo ?? "todos"}
					opciones={types}
					onChange={(v) => update({ tipo: v === "todos" ? null : v })}
					ancho="w-full"
					ariaLabel={t("Type")}
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Rarity")}>
				<div className="flex flex-wrap gap-1">
					{RARITIES.map((r) => {
						const isSet = f.rarezas.includes(r.id);
						return (
							<Button
								key={r.id}
								size="xs"
								variant={isSet ? "default" : "outline"}
								aria-pressed={isSet}
								onClick={() => update({ rarezas: toggleValue(f.rarezas, r.id) })}
							>
								{t(r.nombre)}
							</Button>
						);
					})}
				</div>
			</FilterGroup>
			<FilterGroup titulo={t("Legal in")}>
				<SelectField
					valor={f.formato ?? "todos"}
					opciones={formats}
					onChange={(v) => update({ formato: v === "todos" ? null : v })}
					ancho="w-full"
					ariaLabel={t("Legal in")}
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Mana cost")}>
				<div className="flex items-center gap-1.5">
					<SelectField
						valor={f.coste?.comparador ?? comparisonWithoutCost}
						opciones={comparisons}
						onChange={(comparison) => {
							// Without a number there is no filter: the comparator waits for the first one typed.
							setComparisonWithoutCost(comparison);
							if (f.coste) update({ coste: { ...f.coste, comparador: comparison } });
						}}
						ancho="w-16"
						ariaLabel={t("Compare the cost")}
					/>
					<NumberField
						valor={f.coste?.valor ?? null}
						onChange={(v) =>
							update({
								coste:
									v === null
										? null
										: {
												comparador: f.coste?.comparador ?? comparisonWithoutCost,
												valor: Math.max(0, Math.round(v)),
											},
							})
						}
						min={0}
						max={20}
						paso={1}
						ancho="w-20"
						vacioEsNulo
						ariaLabel={t("Mana cost")}
					/>
				</div>
			</FilterGroup>
			<FilterGroup titulo={t("Set code")}>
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
			<FilterGroup titulo={t("Language")}>
				<SelectField
					valor={f.idioma ?? "any"}
					opciones={languages}
					onChange={(v) => update({ idioma: v === "any" ? null : v })}
					ancho="w-full"
					ariaLabel={t("Language")}
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Results")}>
				<SelectField
					valor={f.unicas}
					opciones={uniqueModes}
					onChange={(v) => update({ unicas: v })}
					ancho="w-full"
					ariaLabel={t("Results")}
				/>
			</FilterGroup>
			{countFilters(f) > 0 && (
				<Button size="sm" variant="outline" onClick={() => useSearch.getState().quitarFiltros()}>
					{t("Clear filters")}
				</Button>
			)}
		</div>
	);
}

function FilterGroup({ titulo: title, children }: { titulo: string; children: React.ReactNode }) {
	return (
		<div className="flex flex-col gap-1.5">
			<span className="text-[11px] font-semibold text-muted-foreground">{title}</span>
			{children}
		</div>
	);
}
