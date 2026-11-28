import { Slot } from "radix-ui";
import { type ComponentType, createContext, type ReactNode, useContext, useState } from "react";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckSummary } from "@/bindings/DeckSummary";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	MenuSheet,
	SheetCheckbox,
	SheetItem,
	SheetSeparator,
	SubSheet,
	SubSheetContent,
	SubSheetRow,
} from "@/components/menu-sheet";
import {
	ContextMenu,
	ContextMenuCheckboxItem,
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
	DropdownMenu,
	DropdownMenuCheckboxItem,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuSeparator,
	DropdownMenuSub,
	DropdownMenuSubContent,
	DropdownMenuSubTrigger,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { DECK_KIND_NAMES } from "@/features/stats/texts";
import { useTransferUi } from "@/features/transfer/store";
import { useFormFactor } from "@/lib/form-factor";
import { useDeckName } from "@/lib/use-deck-name";
import { LANGUAGES, TagDot } from "./parts";
import { useLibrary } from "./store";

/**
 * Lo que se puede hacer con los decks: lo pone la pantalla. Las acciones que
 * faltan no salen en el menú (la pestaña «Jugar» no renombra ni borra).
 */

/** Los formatos que se pueden elegir a mano. */
const DECK_KINDS: DeckKind[] = ["commander", "constructed", "limited"];

export type Actions = {
	abrir: (id: string) => void;
	propiedades: (id: string) => void;
	renombrar?: (d: DeckSummary) => void;
	duplicar?: (d: DeckSummary) => void;
	exportar?: (d: DeckSummary) => void;
	borrar?: (ids: string[]) => void;
	/** Crear una etiqueta y ponérsela a estos decks. */
	nuevaEtiqueta: (ids: string[]) => void;
	/** Los decks seleccionados (si el pulsado está entre ellos, la acción va a todos). */
	seleccion: string[];
};

export const DeckActionsContext = createContext<Actions | null>(null);

function useDeckActions(): Actions {
	const a = useContext(DeckActionsContext);
	if (!a) throw new Error("AccionesDeck sin proveedor");
	return a;
}

type MenuPrimitives = {
	Item: ComponentType<{
		onSelect?: () => void;
		variant?: "default" | "destructive";
		disabled?: boolean;
		children: ReactNode;
	}>;
	Separator: ComponentType;
	Sub: ComponentType<{ children: ReactNode }>;
	SubTrigger: ComponentType<{ children: ReactNode }>;
	SubContent: ComponentType<{ className?: string; children: ReactNode }>;
	CheckboxItem: ComponentType<{
		checked?: boolean | "indeterminate";
		onSelect?: (e: Event) => void;
		children: ReactNode;
	}>;
};

const DROPDOWN: MenuPrimitives = {
	Item: DropdownMenuItem,
	Separator: DropdownMenuSeparator,
	Sub: DropdownMenuSub,
	SubTrigger: DropdownMenuSubTrigger,
	SubContent: DropdownMenuSubContent,
	CheckboxItem: DropdownMenuCheckboxItem,
};

const CONTEXTUAL: MenuPrimitives = {
	Item: ContextMenuItem,
	Separator: ContextMenuSeparator,
	Sub: ContextMenuSub,
	SubTrigger: ContextMenuSubTrigger,
	SubContent: ContextMenuSubContent,
	CheckboxItem: ContextMenuCheckboxItem,
};

/** En el móvil el menú es una hoja de abajo (`HojaMenu`), como todos. */
const SHEET: MenuPrimitives = {
	Item: SheetItem,
	Separator: SheetSeparator,
	Sub: SubSheet,
	SubTrigger: SubSheetRow,
	SubContent: SubSheetContent,
	CheckboxItem: SheetCheckbox,
};

/** Lo que hay en el menú de un deck (o de la selección, si es parte de ella). */
function Items({ deck, M }: { deck: DeckSummary; M: MenuPrimitives }) {
	const { t } = useLang();
	const a = useDeckActions();
	const decks = useLibrary((s) => s.decks) ?? [];
	const tags = useLibrary((s) => s.etiquetas);
	const ids = a.seleccion.includes(deck.id) && a.seleccion.length > 1 ? a.seleccion : [deck.id];
	const several = ids.length > 1;
	const chosen = decks.filter((d) => ids.includes(d.id));
	const allFavorites = chosen.length > 0 && chosen.every((d) => d.pinned);
	const mark = (tag: string): boolean | "indeterminate" => {
		const n = chosen.filter((d) => d.tags.includes(tag)).length;
		return n === 0 ? false : n === chosen.length ? true : "indeterminate";
	};
	const lib = useLibrary.getState();
	const { renombrar: rename, duplicar: duplicate, exportar: exportDeck, borrar: remove } = a;
	return (
		<>
			{!several && (
				<M.Item onSelect={() => a.abrir(deck.id)}>
					<Icon icon="lucide:folder-open" />
					{t("Abrir")}
				</M.Item>
			)}
			<M.Item onSelect={() => void lib.favorito(ids, !allFavorites)}>
				{allFavorites ? <Icon icon="lucide:star-off" /> : <Icon icon="lucide:star" />}
				{allFavorites ? t("Quitar de favoritos") : t("Añadir a favoritos")}
			</M.Item>
			<M.Sub>
				<M.SubTrigger>
					<Icon icon="lucide:tag" />
					{several ? t("Etiquetas de los {n}", { n: ids.length }) : t("Etiquetas")}
				</M.SubTrigger>
				<M.SubContent className="max-h-80 min-w-44 text-xs">
					{tags.map((tag) => {
						const m = mark(tag.id);
						return (
							<M.CheckboxItem
								key={tag.id}
								checked={m}
								onSelect={(e) => {
									// El menú sigue abierto para poner varias.
									e.preventDefault();
									void lib.etiquetar(ids, m === true ? [] : [tag.id], m === true ? [tag.id] : []);
								}}
							>
								<TagDot color={tag.color} icono={tag.icon} />
								<span className="truncate">{tag.name}</span>
							</M.CheckboxItem>
						);
					})}
					{tags.length > 0 && <M.Separator />}
					<M.Item onSelect={() => a.nuevaEtiqueta(ids)}>
						<Icon icon="lucide:plus" />
						{t("Nueva etiqueta…")}
					</M.Item>
				</M.SubContent>
			</M.Sub>
			<M.Sub>
				<M.SubTrigger>
					<Icon icon="lucide:languages" />
					{several ? t("Idioma de los {n}", { n: ids.length }) : t("Idioma")}
				</M.SubTrigger>
				<M.SubContent className="max-h-80 min-w-44 text-xs">
					<M.CheckboxItem
						checked={chosen.every((d) => !d.langOverride)}
						onSelect={() => void lib.idioma(ids, null)}
					>
						{t("Automático (según las cartas)")}
					</M.CheckboxItem>
					<M.Separator />
					{Object.entries(LANGUAGES).map(([code, name]) => (
						<M.CheckboxItem
							key={code}
							checked={
								chosen.length > 0 && chosen.every((d) => d.langOverride === code)
									? true
									: chosen.some((d) => d.langOverride === code)
										? "indeterminate"
										: false
							}
							onSelect={() => void lib.idioma(ids, code)}
						>
							{t(name)}
						</M.CheckboxItem>
					))}
				</M.SubContent>
			</M.Sub>
			<M.Sub>
				<M.SubTrigger>
					<Icon icon="lucide:swords" />
					{several ? t("Formato de los {n}", { n: ids.length }) : t("Formato")}
				</M.SubTrigger>
				<M.SubContent className="min-w-44 text-xs">
					<M.CheckboxItem
						checked={chosen.every((d) => !d.kindOverride)}
						onSelect={() => void lib.clase(ids, null)}
					>
						{t("Automático (según las cartas)")}
					</M.CheckboxItem>
					<M.Separator />
					{DECK_KINDS.map((k) => (
						<M.CheckboxItem
							key={k}
							checked={
								chosen.length > 0 && chosen.every((d) => d.kindOverride === k)
									? true
									: chosen.some((d) => d.kindOverride === k)
										? "indeterminate"
										: false
							}
							onSelect={() => void lib.clase(ids, k)}
						>
							{t(DECK_KIND_NAMES[k] ?? k)}
						</M.CheckboxItem>
					))}
				</M.SubContent>
			</M.Sub>
			{!several && (
				<>
					<M.Item onSelect={() => a.propiedades(deck.id)}>
						<Icon icon="lucide:settings-2" />
						{t("Propiedades…")}
					</M.Item>
					{rename && (
						<M.Item onSelect={() => rename(deck)}>
							<Icon icon="lucide:pencil" />
							{t("Renombrar")}
						</M.Item>
					)}
					{duplicate && (
						<M.Item onSelect={() => duplicate(deck)}>
							<Icon icon="lucide:copy" />
							{t("Duplicar")}
						</M.Item>
					)}
					{exportDeck && (
						<M.Item onSelect={() => exportDeck(deck)}>
							<Icon icon="lucide:package-open" />
							{t("Exportar .pbdeck")}
						</M.Item>
					)}
				</>
			)}
			<M.Item onSelect={() => useTransferUi.getState().abrirCompartir(ids)}>
				<Icon icon="lucide:share-2" />
				{t("Compartir…")}
			</M.Item>
			{remove && (
				<>
					<M.Separator />
					<M.Item variant="destructive" onSelect={() => remove(ids)}>
						<Icon icon="lucide:trash-2" />
						{several ? t("Eliminar los {n}", { n: ids.length }) : t("Eliminar")}
					</M.Item>
				</>
			)}
		</>
	);
}

/** El contenido del desplegable «⋯» de un deck. */
function DeckMenu({ deck }: { deck: DeckSummary }) {
	return (
		<DropdownMenuContent align="end" className="text-xs">
			<Items deck={deck} M={DROPDOWN} />
		</DropdownMenuContent>
	);
}

/**
 * El botón «⋯» de un deck con su menú: un desplegable con ratón y, en el
 * móvil, una hoja de abajo con el nombre del deck de título.
 */
export function DeckMenuButton({
	deck,
	children,
	titulo: title,
}: {
	deck: DeckSummary;
	/** El botón (un `Button`); con `asChild` se usa tal cual de disparador. */
	children: ReactNode;
	titulo?: string;
}) {
	const mobile = useFormFactor().tamano === "movil";
	const deckName = useDeckName();
	const [isOpen, setIsOpen] = useState(false);
	if (mobile)
		return (
			<>
				<Slot.Root onClick={() => setIsOpen(true)} aria-haspopup="dialog">
					{children}
				</Slot.Root>
				<MenuSheet
					abierta={isOpen}
					onCerrar={() => setIsOpen(false)}
					titulo={title ?? deckName(deck.name)}
					sinRelleno
				>
					<Items deck={deck} M={SHEET} />
				</MenuSheet>
			</>
		);
	return (
		<DropdownMenu>
			<DropdownMenuTrigger asChild>{children}</DropdownMenuTrigger>
			<DeckMenu deck={deck} />
		</DropdownMenu>
	);
}

/**
 * El menú del botón derecho alrededor de un deck. `deshabilitado`: sin él
 * (en la biblioteca con el dedo, mantener pulsado elige el deck —`vista-cuadricula.tsx`—
 * y el menú es el «⋯» de cada deck y el de la barra de la selección).
 */
export function DeckContextMenu({
	deck,
	children,
	deshabilitado: disabled,
}: {
	deck: DeckSummary;
	children: ReactNode;
	deshabilitado?: boolean;
}) {
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild disabled={disabled}>
				{children}
			</ContextMenuTrigger>
			<ContextualContent className="text-xs">
				<Items deck={deck} M={CONTEXTUAL} />
			</ContextualContent>
		</ContextMenu>
	);
}
