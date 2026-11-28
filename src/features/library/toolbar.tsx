import { forwardRef, type ReactNode, useState } from "react";
import type { DeckKind } from "@/bindings/DeckKind";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { MenuButton, MenuRow, MenuSheet } from "@/components/menu-sheet";
import { TopBar } from "@/components/top-bar";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuCheckboxItem,
	DropdownMenuContent,
	DropdownMenuLabel,
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { COLORS } from "@/features/stats/texts";
import { useTransferUi } from "@/features/transfer/store";
import { TransferButton } from "@/features/transfer/transfer-button";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useMobileSidebar } from "./mobile-sidebar";
import {
	type ColorMatchMode,
	deckLanguages,
	type GroupBy,
	panelFilterCount,
	type SortOrder,
} from "./organize";
import { DECK_KINDS, FORMATS, LANGUAGES, Pip, TagChip } from "./parts";
import { ascendingByDefault, useAnchor, useFilters, usePrefs } from "./preferences";
import { useLibrary } from "./store";

const SORT_ORDERS: [SortOrder, string][] = [
	["modificado", markForTranslation("Modified")],
	["abierto", markForTranslation("Opened")],
	["creado", markForTranslation("Created")],
	["nombre", markForTranslation("Name")],
	["cartas", markForTranslation("Cards")],
	["precio", markForTranslation("Price")],
	["coste", markForTranslation("Average cost")],
	["colores", markForTranslation("Colours")],
];

const GROUP_OPTIONS: [GroupBy, string][] = [
	["ninguno", markForTranslation("No grouping")],
	["etiqueta", markForTranslation("By tag")],
	["color", markForTranslation("By colours")],
	["clase", markForTranslation("By class")],
	["idioma", markForTranslation("By language")],
];

/** La búsqueda, los filtros, el orden, los grupos y la vista. */
export const Toolbar = forwardRef<
	HTMLInputElement,
	{
		acciones: ReactNode;
		titulo: string;
		/** Móvil: las filas (`FilaMenu`) del «⋯», tras «Enviar / Recibir». */
		menu?: ReactNode;
		/** Móvil: sin la fila del título también de pie (de lado, siempre). */
		enUnaFila?: boolean;
	}
>(function Toolbar(
	{ acciones: actions, titulo: title, menu, enUnaFila: inOneRow = false },
	searchRef,
) {
	const { t } = useLang();
	const toolbarAnchor = useAnchor("barra");
	const actionsAnchor = useAnchor("acciones");
	const p = usePrefs();
	const { filtros: f, ponerFiltros: updateFilters } = useFilters();
	const { tamano: size, horizontal } = useFormFactor();
	const [sheet, setSheet] = useState(false);
	if (size === "movil") {
		// Móvil: la barra de arriba de siempre (título, la acción principal y el
		// «⋯» con lo secundario) y debajo el buscador con Etiquetas y «Filtros y
		// orden», que abren hojas.
		const n = panelFilterCount(f);
		const hasTagFilters = f.etiquetas.length > 0 || f.favoritos || f.sinEtiqueta;
		const oneRow = inOneRow || horizontal;
		const actionsAndMenu = (
			<>
				{actions}
				<MenuButton etiqueta={t("More actions")} titulo={title}>
					<MenuRow
						icono="lucide:arrow-left-right"
						texto={t("Send / Receive")}
						onClick={() => useTransferUi.getState().abrirPasar()}
					/>
					{menu}
				</MenuButton>
			</>
		);
		return (
			<div className="flex min-w-0 shrink-0 flex-col" data-tutorial={toolbarAnchor}>
				{!oneRow && (
					<TopBar titulo={title} data-tutorial={actionsAnchor}>
						{actionsAndMenu}
					</TopBar>
				)}
				<div className="flex min-w-0 items-center gap-1 border-b px-2 py-1.5">
					<Button
						size="icon-sm"
						variant={hasTagFilters ? "secondary" : "ghost"}
						onClick={() => useMobileSidebar.getState().poner(true)}
						aria-label={t("Tags")}
					>
						<Icon icon="lucide:tags" />
					</Button>
					<div className="relative min-w-0 flex-1">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							ref={searchRef}
							value={f.texto}
							onChange={(e) => updateFilters({ texto: e.target.value })}
							placeholder={t("Search decks, cards, notes…")}
							className="h-10 pl-8 text-sm"
							type="search"
						/>
					</div>
					<Button
						size="icon-sm"
						variant={n > 0 ? "secondary" : "ghost"}
						onClick={() => setSheet(true)}
						aria-label={t("Filters and sorting")}
						className="relative"
					>
						<Icon icon="lucide:sliders-horizontal" />
						{n > 0 && (
							<span className="absolute top-0.5 right-0.5 rounded-full bg-primary px-1 text-[10px] leading-4 text-primary-foreground">
								{n}
							</span>
						)}
					</Button>
					{oneRow && (
						<div className="flex shrink-0 items-center gap-1" data-tutorial={actionsAnchor}>
							{actionsAndMenu}
						</div>
					)}
				</div>
				<FiltersAndSortSheet abierta={sheet} onCerrar={() => setSheet(false)} />
			</div>
		);
	}
	return (
		<div
			className="flex flex-wrap items-center gap-2 border-b px-3 py-2"
			data-tutorial={toolbarAnchor}
		>
			<WithTooltip content={p.lateral ? t("Hide tags") : t("Show tags")}>
				<Button
					size="icon-sm"
					variant="ghost"
					onClick={() => p.poner({ lateral: !p.lateral })}
					aria-label={t("Tags")}
					className={cn(p.lateral && "text-primary")}
				>
					<Icon icon="lucide:panel-left" />
				</Button>
			</WithTooltip>
			<h2 className="text-sm font-semibold">{title}</h2>
			<div className="relative w-72">
				<Icon
					icon="lucide:search"
					className="pointer-events-none absolute top-2 left-2 size-3.5 text-muted-foreground"
				/>
				<Input
					ref={searchRef}
					value={f.texto}
					onChange={(e) => updateFilters({ texto: e.target.value })}
					placeholder={t("Search decks, cards, notes…")}
					className="h-7 pl-7 text-xs"
					type="search"
				/>
			</div>
			<FilterPanel />

			<div className="mx-1 h-5 w-px bg-border" />

			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button size="sm" variant="ghost" className="h-7 text-xs">
						{p.ascendente ? (
							<Icon icon="lucide:arrow-up-narrow-wide" />
						) : (
							<Icon icon="lucide:arrow-down-wide-narrow" />
						)}
						{t(SORT_ORDERS.find(([o]) => o === p.orden)?.[1] ?? "")}
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-xs">
					<DropdownMenuLabel className="text-[10px] text-muted-foreground uppercase">
						{t("Sort by")}
					</DropdownMenuLabel>
					<DropdownMenuRadioGroup
						value={p.orden}
						onValueChange={(v) => {
							const o = v as SortOrder;
							p.poner({ orden: o, ascendente: ascendingByDefault(o) });
						}}
					>
						{SORT_ORDERS.map(([o, name]) => (
							<DropdownMenuRadioItem key={o} value={o}>
								{t(name)}
							</DropdownMenuRadioItem>
						))}
					</DropdownMenuRadioGroup>
					<DropdownMenuSeparator />
					<DropdownMenuCheckboxItem
						checked={p.ascendente}
						onCheckedChange={(v) => p.poner({ ascendente: v === true })}
					>
						{t("Ascending")}
					</DropdownMenuCheckboxItem>
					<DropdownMenuCheckboxItem
						checked={p.favoritosArriba}
						onCheckedChange={(v) => p.poner({ favoritosArriba: v === true })}
					>
						{t("Favourites first")}
					</DropdownMenuCheckboxItem>
				</DropdownMenuContent>
			</DropdownMenu>

			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button
						size="sm"
						variant="ghost"
						className={cn("h-7 text-xs", p.agrupar !== "ninguno" && "text-primary")}
					>
						<Icon icon="lucide:group" />
						{t(GROUP_OPTIONS.find(([a]) => a === p.agrupar)?.[1] ?? "")}
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-xs">
					<DropdownMenuRadioGroup
						value={p.agrupar}
						onValueChange={(v) => p.poner({ agrupar: v as GroupBy })}
					>
						{GROUP_OPTIONS.map(([a, name]) => (
							<DropdownMenuRadioItem key={a} value={a}>
								{t(name)}
							</DropdownMenuRadioItem>
						))}
					</DropdownMenuRadioGroup>
					{p.agrupar === "etiqueta" && (
						<p className="max-w-56 px-2 py-1.5 text-[10px] leading-snug text-muted-foreground">
							{t("A deck with several tags shows up under each one.")}
						</p>
					)}
				</DropdownMenuContent>
			</DropdownMenu>

			<ToggleGroup
				type="single"
				size="sm"
				variant="outline"
				value={p.vista}
				onValueChange={(v) => v && p.poner({ vista: v as "cuadricula" | "lista" })}
			>
				<WithTooltip content={t("Grid")}>
					<ToggleGroupItem value="cuadricula" aria-label={t("Grid")} className="h-7">
						<Icon icon="lucide:layout-grid" />
					</ToggleGroupItem>
				</WithTooltip>
				<WithTooltip content={t("List")}>
					<ToggleGroupItem value="lista" aria-label={t("List")} className="h-7">
						<Icon icon="lucide:list" />
					</ToggleGroupItem>
				</WithTooltip>
			</ToggleGroup>
			{p.vista === "cuadricula" && (
				<ToggleGroup
					type="single"
					size="sm"
					value={p.tamano}
					onValueChange={(v) => v && p.poner({ tamano: v as "s" | "m" | "l" })}
					aria-label={t("Size")}
				>
					{(["s", "m", "l"] as const).map((x) => (
						<WithTooltip
							key={x}
							content={x === "s" ? t("Small") : x === "m" ? t("Medium") : t("Large")}
						>
							<ToggleGroupItem
								value={x}
								aria-label={x === "s" ? t("Small") : x === "m" ? t("Medium") : t("Large")}
								className="h-7 w-7 font-mono text-[10px] uppercase"
							>
								{x}
							</ToggleGroupItem>
						</WithTooltip>
					))}
				</ToggleGroup>
			)}
			<div className="ml-auto flex items-center gap-1.5" data-tutorial={actionsAnchor}>
				<TransferButton />
				{actions}
			</div>
		</div>
	);
});

/** El desplegable de filtros: colores, clase, formato, idioma… */
function FilterPanel() {
	const { t } = useLang();
	const { filtros: f } = useFilters();
	const n = panelFilterCount(f);
	return (
		<Popover>
			<PopoverTrigger asChild>
				<Button size="sm" variant={n > 0 ? "secondary" : "ghost"} className="h-7 text-xs">
					<Icon icon="lucide:filter" />
					{t("Filters")}
					{n > 0 && (
						<span className="rounded-full bg-primary px-1.5 text-[10px] text-primary-foreground">
							{n}
						</span>
					)}
				</Button>
			</PopoverTrigger>
			<PopoverContent align="start" className="flex w-80 flex-col gap-3 text-xs">
				<FiltersContent />
			</PopoverContent>
		</Popover>
	);
}

/** Lo que filtra el panel: colores, clase, formato, idioma… (en el desplegable y en la hoja del móvil). */
function FiltersContent() {
	const { t } = useLang();
	const { filtros: f, ponerFiltros: updateFilters } = useFilters();
	const details = useLibrary((s) => s.detalles);
	const n = panelFilterCount(f);
	// Los idiomas que hay en la biblioteca.
	const decks = useLibrary((s) => s.decks);
	const languages = [
		...new Set((decks ?? []).flatMap((d) => deckLanguages(d, details[d.id]))),
	].sort();
	const toggle = <T,>(list: T[], x: T) =>
		list.includes(x) ? list.filter((y) => y !== x) : [...list, x];
	return (
		<>
			<FilterBlock titulo={t("Colours")}>
				<div className="flex items-center gap-1.5">
					{["W", "U", "B", "R", "G", "C"].map((c) => (
						<button
							type="button"
							key={c}
							onClick={() => updateFilters({ colores: toggle(f.colores, c) })}
							className={cn(
								"rounded-full transition-opacity",
								f.colores.includes(c)
									? "ring-2 ring-primary ring-offset-1 ring-offset-background"
									: "opacity-40 hover:opacity-80",
							)}
							aria-pressed={f.colores.includes(c)}
							aria-label={t(COLORS[c]?.nombre ?? c)}
						>
							<Pip color={c} className="size-6 text-[11px]" />
						</button>
					))}
				</div>
				<ToggleGroup
					type="single"
					size="sm"
					variant="outline"
					value={f.modoColor}
					onValueChange={(v) => v && updateFilters({ modoColor: v as ColorMatchMode })}
					className="w-full"
				>
					<ToggleGroupItem value="incluye" className="flex-1 text-[11px]">
						{t("Includes them")}
					</ToggleGroupItem>
					<ToggleGroupItem value="exacto" className="flex-1 text-[11px]">
						{t("Exactly")}
					</ToggleGroupItem>
					<ToggleGroupItem value="dentro" className="flex-1 text-[11px]">
						{t("At most")}
					</ToggleGroupItem>
				</ToggleGroup>
				<p className="text-[10px] leading-snug text-muted-foreground">
					{f.modoColor === "incluye"
						? t("Decks that use at least those colours.")
						: f.modoColor === "exacto"
							? t("Decks with exactly that colour identity.")
							: t("Decks that use no other colours (they fit that identity).")}
				</p>
			</FilterBlock>
			<FilterBlock titulo={t("Class")}>
				<div className="flex flex-wrap gap-1.5">
					{(Object.keys(DECK_KINDS) as DeckKind[]).map((k) => (
						<Button
							key={k}
							size="xs"
							variant={f.clases.includes(k) ? "default" : "outline"}
							onClick={() => updateFilters({ clases: toggle(f.clases, k) })}
						>
							{t(DECK_KINDS[k])}
						</Button>
					))}
				</div>
			</FilterBlock>
			<FilterBlock titulo={t("Legal in")}>
				<div className="flex flex-wrap gap-1">
					{Object.entries(FORMATS).map(([k, name]) => (
						<Button
							key={k}
							size="xs"
							variant={f.formato === k ? "default" : "outline"}
							onClick={() => updateFilters({ formato: f.formato === k ? null : k })}
						>
							{name}
						</Button>
					))}
				</div>
			</FilterBlock>
			{languages.length > 0 && (
				<FilterBlock titulo={t("Card language")}>
					<div className="flex flex-wrap gap-1">
						{languages.map((l) => (
							<Button
								key={l}
								size="xs"
								variant={f.idioma === l ? "default" : "outline"}
								onClick={() => updateFilters({ idioma: f.idioma === l ? null : l })}
							>
								{t(LANGUAGES[l] ?? l.toUpperCase())}
							</Button>
						))}
					</div>
				</FilterBlock>
			)}
			<label className="flex items-center justify-between gap-2">
				{t("With cards designed in the app")}
				<Switch checked={f.conDisenos} onCheckedChange={(v) => updateFilters({ conDisenos: v })} />
			</label>
			<label className="flex items-center justify-between gap-2">
				{t("With custom images")}
				<Switch checked={f.conPropias} onCheckedChange={(v) => updateFilters({ conPropias: v })} />
			</label>
			{n > 0 && (
				<Button
					size="sm"
					variant="ghost"
					className="self-start"
					onClick={() =>
						updateFilters({
							colores: [],
							clases: [],
							formato: null,
							idioma: null,
							conDisenos: false,
							conPropias: false,
						})
					}
				>
					<Icon icon="lucide:x" />
					{t("Clear these filters")}
				</Button>
			)}
		</>
	);
}

/**
 * **«Filtros y orden» del móvil**: una hoja con todo lo que en escritorio
 * está repartido en desplegables — ordenar, agrupar, la vista y los filtros —
 * con las mismas preferencias y los mismos filtros.
 */
function FiltersAndSortSheet({
	abierta: isOpen,
	onCerrar: onClose,
}: {
	abierta: boolean;
	onCerrar: () => void;
}) {
	const { t } = useLang();
	const p = usePrefs();
	return (
		<MenuSheet
			abierta={isOpen}
			onCerrar={onClose}
			titulo={t("Filters and sorting")}
			cuerpoClassName="text-sm"
		>
			<FilterBlock titulo={t("Sort by")}>
				<div className="flex flex-wrap gap-1.5">
					{SORT_ORDERS.map(([o, name]) => (
						<Button
							key={o}
							size="sm"
							variant={p.orden === o ? "default" : "outline"}
							onClick={() => p.poner({ orden: o, ascendente: ascendingByDefault(o) })}
						>
							{t(name)}
						</Button>
					))}
				</div>
				<label className="flex items-center justify-between gap-2">
					{t("Ascending")}
					<Switch checked={p.ascendente} onCheckedChange={(v) => p.poner({ ascendente: v })} />
				</label>
				<label className="flex items-center justify-between gap-2">
					{t("Favourites first")}
					<Switch
						checked={p.favoritosArriba}
						onCheckedChange={(v) => p.poner({ favoritosArriba: v })}
					/>
				</label>
			</FilterBlock>
			<FilterBlock titulo={t("Group")}>
				<div className="flex flex-wrap gap-1.5">
					{GROUP_OPTIONS.map(([a, name]) => (
						<Button
							key={a}
							size="sm"
							variant={p.agrupar === a ? "default" : "outline"}
							onClick={() => p.poner({ agrupar: a })}
						>
							{t(name)}
						</Button>
					))}
				</div>
				{p.agrupar === "etiqueta" && (
					<p className="text-xs leading-snug text-muted-foreground">
						{t("A deck with several tags shows up under each one.")}
					</p>
				)}
			</FilterBlock>
			<FilterBlock titulo={t("View")}>
				<ToggleGroup
					type="single"
					size="sm"
					variant="outline"
					value={p.vista}
					onValueChange={(v) => v && p.poner({ vista: v as "cuadricula" | "lista" })}
					className="w-full"
				>
					<ToggleGroupItem value="cuadricula" className="flex-1 gap-1.5">
						<Icon icon="lucide:layout-grid" />
						{t("Grid")}
					</ToggleGroupItem>
					<ToggleGroupItem value="lista" className="flex-1 gap-1.5">
						<Icon icon="lucide:list" />
						{t("List")}
					</ToggleGroupItem>
				</ToggleGroup>
			</FilterBlock>
			<div className="flex flex-col gap-3 border-t pt-4">
				<span className="text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
					{t("Filters")}
				</span>
				<FiltersContent />
			</div>
		</MenuSheet>
	);
}

function FilterBlock({ titulo: title, children }: { titulo: string; children: ReactNode }) {
	return (
		<div className="flex flex-col gap-1.5">
			<span className="text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
				{title}
			</span>
			{children}
		</div>
	);
}

/** Los filtros puestos, como fichas que se quitan con la ×. */
export function ActiveFilters() {
	const { t } = useLang();
	const { filtros: f, ponerFiltros: updateFilters, limpiar: clear } = useFilters();
	const tags = useLibrary((s) => s.etiquetas);
	const chips: { clave: string; contenido: ReactNode; quitar: () => void }[] = [];
	if (f.favoritos)
		chips.push({
			clave: "fav",
			contenido: t("Favourites"),
			quitar: () => updateFilters({ favoritos: false }),
		});
	if (f.sinEtiqueta)
		chips.push({
			clave: "sin",
			contenido: t("Untagged"),
			quitar: () => updateFilters({ sinEtiqueta: false }),
		});
	for (const id of f.etiquetas) {
		const tag = tags.find((x) => x.id === id);
		if (tag)
			chips.push({
				clave: `t${id}`,
				contenido: <TagChip tag={tag} />,
				quitar: () => updateFilters({ etiquetas: f.etiquetas.filter((x) => x !== id) }),
			});
	}
	if (f.colores.length > 0)
		chips.push({
			clave: "col",
			contenido: (
				<span className="inline-flex items-center gap-1">
					{f.modoColor === "exacto"
						? t("Exactly")
						: f.modoColor === "dentro"
							? t("At most")
							: t("Includes")}
					{f.colores.map((c) => (
						<Pip key={c} color={c} />
					))}
				</span>
			),
			quitar: () => updateFilters({ colores: [] }),
		});
	for (const k of f.clases)
		chips.push({
			clave: `k${k}`,
			contenido: t(DECK_KINDS[k]),
			quitar: () => updateFilters({ clases: f.clases.filter((x) => x !== k) }),
		});
	if (f.formato)
		chips.push({
			clave: "fmt",
			contenido: t("Legal in {f}", { f: FORMATS[f.formato] ?? f.formato }),
			quitar: () => updateFilters({ formato: null }),
		});
	if (f.idioma) {
		const language = f.idioma;
		chips.push({
			clave: "idi",
			contenido: t("Language: {i}", { i: t(LANGUAGES[language] ?? language.toUpperCase()) }),
			quitar: () => updateFilters({ idioma: null }),
		});
	}
	if (f.conDisenos)
		chips.push({
			clave: "dis",
			contenido: t("With designed"),
			quitar: () => updateFilters({ conDisenos: false }),
		});
	if (f.conPropias)
		chips.push({
			clave: "pro",
			contenido: t("With custom"),
			quitar: () => updateFilters({ conPropias: false }),
		});
	if (chips.length === 0) return null;
	return (
		<div className="flex flex-wrap items-center gap-1.5 border-b bg-muted/30 px-3 py-1.5 text-[11px]">
			{chips.map((x) => (
				<span
					key={x.clave}
					className="inline-flex items-center gap-1 rounded-full border bg-background py-0.5 pr-0.5 pl-2"
				>
					{x.contenido}
					<button
						type="button"
						onClick={x.quitar}
						className="rounded-full p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground [[data-tactil]_&]:p-2.5"
						aria-label={t("Remove")}
					>
						<Icon icon="lucide:x" className="size-3" />
					</button>
				</span>
			))}
			{chips.length > 1 && (
				<button
					type="button"
					onClick={() => clear()}
					className="text-muted-foreground underline-offset-2 hover:text-foreground hover:underline [[data-tactil]_&]:min-h-11 [[data-tactil]_&]:px-2"
				>
					{t("Clear all")}
				</button>
			)}
		</div>
	);
}
