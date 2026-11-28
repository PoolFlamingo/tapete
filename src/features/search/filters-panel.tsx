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
	{ id: "w", simbolo: "W", nombre: "Blanco" },
	{ id: "u", simbolo: "U", nombre: "Azul" },
	{ id: "b", simbolo: "B", nombre: "Negro" },
	{ id: "r", simbolo: "R", nombre: "Rojo" },
	{ id: "g", simbolo: "G", nombre: "Verde" },
	{ id: "c", simbolo: "C", nombre: "Incoloro" },
];

/** Las rarezas de la búsqueda, con su nombre en la pantalla. */
export const RARITIES = [
	{ id: "common", nombre: "Común" },
	{ id: "uncommon", nombre: "Infrecuente" },
	{ id: "rare", nombre: "Rara" },
	{ id: "mythic", nombre: "Mítica" },
];

/** Nombres propios de los formatos: no se traducen. */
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

/** Qué se quita y qué se pone al pulsar un valor de una lista de elegidos. */
function toggleValue(list: string[], value: string): string[] {
	return list.includes(value) ? list.filter((x) => x !== value) : [...list, value];
}

/** Lo que se puede afinar de una búsqueda: en el lateral o en una hoja, según el formato. */
export function FiltersPanel() {
	const { t } = useLang();
	const f = useSearch((s) => s.filtros);
	const update = useSearch((s) => s.poner);
	const languages = useFilterLanguages();
	const [comparisonWithoutCost, setComparisonWithoutCost] = useState<CostComparator>("igual");

	const modes: SelectOption<ColorMode>[] = [
		{ valor: "incluye", etiqueta: t("Incluye estos colores") },
		{ valor: "exactos", etiqueta: t("Exactamente estos colores") },
		{ valor: "identidad", etiqueta: t("Identidad dentro de estos") },
	];
	const types: SelectOption<string>[] = [
		{ valor: "todos", etiqueta: t("Todos los tipos") },
		{ valor: "creature", etiqueta: t("Criaturas") },
		{ valor: "instant", etiqueta: t("Instantáneos") },
		{ valor: "sorcery", etiqueta: t("Conjuros") },
		{ valor: "artifact", etiqueta: t("Artefactos") },
		{ valor: "enchantment", etiqueta: t("Encantamientos") },
		{ valor: "planeswalker", etiqueta: t("Planeswalkers") },
		{ valor: "battle", etiqueta: t("Batallas") },
		{ valor: "land", etiqueta: t("Tierras") },
	];
	const formats: SelectOption<string>[] = [
		{ valor: "todos", etiqueta: t("Cualquier formato") },
		...Object.entries(FORMATS).map(([value, label]) => ({ valor: value, etiqueta: label })),
	];
	const comparisons: SelectOption<CostComparator>[] = [
		{ valor: "igual", etiqueta: "=" },
		{ valor: "minimo", etiqueta: "≥" },
		{ valor: "maximo", etiqueta: "≤" },
	];
	const uniqueModes: SelectOption<CardUniqueness>[] = [
		{ valor: "cartas", etiqueta: t("Una por carta") },
		{ valor: "arte", etiqueta: t("Una por ilustración") },
		{ valor: "impresiones", etiqueta: t("Todas las impresiones") },
	];

	return (
		<div className="flex flex-col gap-4">
			<FilterGroup titulo={t("Colores")}>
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
					ariaLabel={t("Colores")}
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Tipo")}>
				<SelectField
					valor={f.tipo ?? "todos"}
					opciones={types}
					onChange={(v) => update({ tipo: v === "todos" ? null : v })}
					ancho="w-full"
					ariaLabel={t("Tipo")}
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Rareza")}>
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
			<FilterGroup titulo={t("Legal en")}>
				<SelectField
					valor={f.formato ?? "todos"}
					opciones={formats}
					onChange={(v) => update({ formato: v === "todos" ? null : v })}
					ancho="w-full"
					ariaLabel={t("Legal en")}
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Coste de maná")}>
				<div className="flex items-center gap-1.5">
					<SelectField
						valor={f.coste?.comparador ?? comparisonWithoutCost}
						opciones={comparisons}
						onChange={(comparison) => {
							// Sin número no hay filtro: el comparador espera al primero que se escriba.
							setComparisonWithoutCost(comparison);
							if (f.coste) update({ coste: { ...f.coste, comparador: comparison } });
						}}
						ancho="w-16"
						ariaLabel={t("Comparar el coste")}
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
						ariaLabel={t("Coste de maná")}
					/>
				</div>
			</FilterGroup>
			<FilterGroup titulo={t("Código del set")}>
				<Input
					value={f.set ?? ""}
					onChange={(e) => update({ set: e.target.value || null })}
					placeholder="MH3"
					aria-label={t("Código del set")}
					autoCapitalize="characters"
					autoCorrect="off"
					spellCheck={false}
					className="h-7 text-xs uppercase placeholder:normal-case"
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Idioma")}>
				<SelectField
					valor={f.idioma ?? "any"}
					opciones={languages}
					onChange={(v) => update({ idioma: v === "any" ? null : v })}
					ancho="w-full"
					ariaLabel={t("Idioma")}
				/>
			</FilterGroup>
			<FilterGroup titulo={t("Resultados")}>
				<SelectField
					valor={f.unicas}
					opciones={uniqueModes}
					onChange={(v) => update({ unicas: v })}
					ancho="w-full"
					ariaLabel={t("Resultados")}
				/>
			</FilterGroup>
			{countFilters(f) > 0 && (
				<Button size="sm" variant="outline" onClick={() => useSearch.getState().quitarFiltros()}>
					{t("Quitar los filtros")}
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
