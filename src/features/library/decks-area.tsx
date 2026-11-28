import { type ReactNode, useMemo, useState } from "react";
import type { DeckSummary } from "@/bindings/DeckSummary";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Empty,
	EmptyContent,
	EmptyDescription,
	EmptyHeader,
	EmptyMedia,
	EmptyTitle,
} from "@/components/ui/empty";
import { ScrollArea } from "@/components/ui/scroll-area";
import { ScrollRootContext } from "@/features/preview/visibility";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { GridView } from "./grid-view";
import { ListView } from "./list-view";
import {
	filterDecks,
	type Group,
	type GroupKey,
	groupDecks,
	hasFilters,
	sortDecks,
} from "./organize";
import { ColorIdentityPips, colorsName, DECK_KINDS, LANGUAGES, TagChip, useMoney } from "./parts";
import { useAnchor, useFilters, usePrefs } from "./preferences";
import { useLibrary } from "./store";
import { ActiveFilters } from "./toolbar";

export type Organized = {
	visibles: DeckSummary[];
	grupos: Group[];
	plegados: Set<string>;
	plegar: (id: string) => void;
	/** Los ids en el orden de la pantalla (sin repetir ni los de grupos plegados). */
	enPantalla: string[];
};

/** Los decks de la biblioteca filtrados, ordenados y repartidos en grupos con lo que dice la pantalla. */
export function useOrganized(): Organized {
	const decks = useLibrary((s) => s.decks);
	const details = useLibrary((s) => s.detalles);
	const tags = useLibrary((s) => s.etiquetas);
	const prefs = usePrefs();
	const { filtros: filters } = useFilters();
	const [collapsed, setCollapsed] = useState<Set<string>>(new Set());

	const visibleList = useMemo(
		() =>
			sortDecks(
				filterDecks(decks ?? [], details, tags, filters),
				details,
				prefs.orden,
				prefs.ascendente,
				prefs.favoritosArriba,
			),
		[decks, details, tags, filters, prefs.orden, prefs.ascendente, prefs.favoritosArriba],
	);
	const groups = useMemo(
		() => groupDecks(visibleList, details, tags, prefs.agrupar),
		[visibleList, details, tags, prefs.agrupar],
	);
	const onScreen = useMemo(
		() => [
			...new Set(
				groups.filter((g) => !collapsed.has(g.id)).flatMap((g) => g.decks.map((d) => d.id)),
			),
		],
		[groups, collapsed],
	);
	const toggleCollapsed = (id: string) =>
		setCollapsed((p) => {
			const n = new Set(p);
			if (n.has(id)) n.delete(id);
			else n.add(id);
			return n;
		});
	return {
		visibles: visibleList,
		grupos: groups,
		plegados: collapsed,
		plegar: toggleCollapsed,
		enPantalla: onScreen,
	};
}

/**
 * Lo que hay bajo la barra: las fichas de los filtros, los decks (en grupos,
 * en cuadrícula o en lista) y el pie. `flotante` va encima, en el borde de
 * abajo (la barra de la selección de la biblioteca).
 */
export function DecksArea({
	org: organized,
	flotante: floating,
}: {
	org: Organized;
	flotante?: ReactNode;
}) {
	const { t } = useLang();
	const decks = useLibrary((s) => s.decks);
	const counting = useLibrary((s) => s.contando);
	const prefs = usePrefs();
	const { filtros: filters, limpiar: clear } = useFilters();
	const anchor = useAnchor("decks");
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const totalDecks = decks?.length ?? 0;
	const ViewComponent = prefs.vista === "lista" ? ListView : GridView;
	const isGrouped = prefs.agrupar !== "ninguno";
	return (
		<div className="relative flex min-w-0 flex-1 flex-col" data-tutorial={anchor}>
			<ActiveFilters />
			{floating}
			<ScrollArea className="min-h-0 flex-1" onViewportChange={setViewport}>
				<ScrollRootContext.Provider value={viewport}>
					{decks === null ? null : totalDecks === 0 ? (
						<Empty className="mt-16">
							<EmptyHeader>
								<EmptyMedia variant="icon">
									<Icon icon="lucide:layers" />
								</EmptyMedia>
								<EmptyTitle>{t("No hay decks guardados")}</EmptyTitle>
								<EmptyDescription>
									{t(
										"Los decks se guardan solos mientras trabajas: pega una lista o añade cartas en la pestaña «Deck».",
									)}
								</EmptyDescription>
							</EmptyHeader>
							<EmptyContent>
								<Button size="sm" onClick={() => useUi.getState().setVista("deck")}>
									<Icon icon="lucide:plus" className="size-4" />
									{t("Empezar un deck")}
								</Button>
							</EmptyContent>
						</Empty>
					) : organized.visibles.length === 0 ? (
						<Empty className="mt-16">
							<EmptyHeader>
								<EmptyMedia variant="icon">
									<Icon icon="lucide:filter-x" />
								</EmptyMedia>
								<EmptyTitle>{t("Ningún deck coincide")}</EmptyTitle>
								<EmptyDescription>
									{counting
										? t("Aún se están calculando los colores y precios de los decks.")
										: t("Prueba con otra búsqueda o quita algún filtro.")}
								</EmptyDescription>
							</EmptyHeader>
							{hasFilters(filters) && (
								<EmptyContent>
									<Button size="sm" variant="outline" onClick={clear}>
										<Icon icon="lucide:x" />
										{t("Quitar los filtros")}
									</Button>
								</EmptyContent>
							)}
						</Empty>
					) : (
						<div className="flex flex-col gap-2.5 p-2.5">
							{organized.grupos.map((g) =>
								isGrouped ? (
									<section key={g.id} className="flex flex-col gap-2.5">
										<button
											type="button"
											onClick={() => organized.plegar(g.id)}
											className="flex items-center gap-2 self-start rounded-md px-1 py-0.5 text-xs font-semibold hover:bg-accent [[data-tactil]_&]:min-h-11"
										>
											<Icon
												icon="lucide:chevron-right"
												className={cn(
													"size-3.5 text-muted-foreground transition-transform",
													!organized.plegados.has(g.id) && "rotate-90",
												)}
											/>
											<GroupTitle clave={g.clave} contando={counting} />
											<span className="font-mono text-[10px] font-normal text-muted-foreground tabular-nums">
												{g.decks.length}
											</span>
										</button>
										{!organized.plegados.has(g.id) && <ViewComponent decks={g.decks} />}
									</section>
								) : (
									<ViewComponent key={g.id} decks={g.decks} />
								),
							)}
						</div>
					)}
				</ScrollRootContext.Provider>
			</ScrollArea>
			<Footer visibles={organized.visibles} total={totalDecks} />
		</div>
	);
}

/** El título de un grupo según de qué es. */
function GroupTitle({ clave: c, contando: counting }: { clave: GroupKey; contando: boolean }) {
	const { t } = useLang();
	switch (c.tipo) {
		case "todos":
			return <span>{t("Todos los decks")}</span>;
		case "etiqueta":
			return <TagChip tag={c.tag} className="text-[11px]" />;
		case "sinEtiqueta":
			return <span className="text-muted-foreground">{t("Sin etiqueta")}</span>;
		case "color":
			return (
				<span className="flex items-center gap-1.5">
					<ColorIdentityPips colores={c.colores} />
					{t(colorsName(c.colores))}
				</span>
			);
		case "clase":
			return <span>{t(DECK_KINDS[c.clase])}</span>;
		case "idioma":
			return c.idioma ? (
				<span>{t(LANGUAGES[c.idioma] ?? c.idioma.toUpperCase())}</span>
			) : (
				<span className="text-muted-foreground">{t("Sin idioma")}</span>
			);
		case "sinDatos":
			return (
				<span className="text-muted-foreground">
					{counting ? t("Calculando…") : t("Sin datos")}
				</span>
			);
	}
}

/** Abajo: cuántos se ven, cuántas cartas suman y lo que costarían. */
function Footer({ visibles: visibleList, total }: { visibles: DeckSummary[]; total: number }) {
	const { t } = useLang();
	const details = useLibrary((s) => s.detalles);
	const counting = useLibrary((s) => s.contando);
	const money = useMoney();
	let cards = 0;
	let eur = 0;
	let usd = 0;
	let hasEur = false;
	for (const d of visibleList) {
		cards += d.cardCount;
		const x = details[d.id];
		if (x?.priceEur != null) {
			eur += x.priceEur;
			hasEur = true;
		}
		if (x?.priceUsd != null) usd += x.priceUsd;
	}
	const price = hasEur ? money(eur, "EUR") : usd > 0 ? money(usd, "USD") : null;
	const parts: [string, ReactNode][] = [
		[
			"decks",
			visibleList.length === total
				? t("{n} decks", { n: total })
				: t("Mostrando {a} de {b} decks", { a: visibleList.length, b: total }),
		],
		["cartas", t("{n} cartas", { n: cards })],
	];
	if (price) parts.push(["precio", `≈ ${price}`]);
	return (
		<footer className="flex items-center gap-2 border-t px-3 py-1 text-[10px] text-muted-foreground">
			{parts.map(([k, p], i) => (
				<span key={k} className="flex items-center gap-2">
					{i > 0 && <span aria-hidden>·</span>}
					{p}
				</span>
			))}
			{counting && (
				<span className="ml-auto animate-pulse">{t("Calculando colores y precios…")}</span>
			)}
		</footer>
	);
}
