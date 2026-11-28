import type { ReactNode } from "react";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { Format } from "@/bindings/Format";
import { Row } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectSeparator,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { cn } from "@/lib/utils";
import { MAX_NAME_LENGTH } from "./name";

/** The game list selector's value for the whole deck (Radix does not accept ""). */
export const WHOLE_DECK = "*";

/**
 * **The start panel of "Play" on mobile**: just enough to start, always in view
 * (at the bottom upright, on the right sideways) so that the decks keep the rest
 * of the screen. The format and the list go here; the rest (name, life,
 * mulligan, assists, sparring, playmat) in the "Options" sheet, which is the
 * same list of fields as on desktop.
 */
export function MobileStartPanel({
	lado: side,
	extra,
	guardada: savedGame,
	nombre: name,
	onNombre: onName,
	formato: format,
	formatos: formats,
	onFormato: onFormat,
	listas: lists,
	listaId: listId,
	onLista: onList,
	pideLista: requiresList,
	sinLista: noList,
	onNuevaLista: onNewList,
	onEditarLista: onEditList,
	opciones: options,
	abiertas: areOpen,
	onAbiertas: onOpenChange,
	botones: buttons,
}: {
	/** Sideways (the phone in landscape): a column on the right with its own scroll. */
	lado: boolean;
	/** What goes at the very top (returning to an online game). */
	extra?: ReactNode;
	guardada: { texto: string; seguir: () => void; descartar: () => void; ocupado: boolean } | null;
	nombre: string;
	onNombre: (v: string) => void;
	formato: Format;
	formatos: { valor: Format; etiqueta: string }[];
	onFormato: (f: Format) => void;
	/** The chosen deck's lists (`null`: no deck or they have not arrived yet). */
	listas: DeckGameLists | null;
	listaId: string | null;
	onLista: (id: string | null) => void;
	pideLista: boolean;
	sinLista: boolean;
	onNuevaLista: () => void;
	onEditarLista: () => void;
	/** The fields of the "Options" sheet. */
	opciones: ReactNode;
	abiertas: boolean;
	onAbiertas: (v: boolean) => void;
	/** The start buttons. */
	botones: ReactNode;
}) {
	const { t } = useLang();
	const noListAtAll = requiresList && (lists?.listas.length ?? 0) === 0;
	const fields = (
		<div className="flex flex-col gap-2">
			{savedGame && (
				<div className="flex min-w-0 items-center gap-2 rounded-lg border border-primary/40 bg-primary/5 py-1 pr-1 pl-2.5">
					<div className="flex min-w-0 flex-1 flex-col">
						<span className="truncate text-xs font-semibold">{t("Unfinished game")}</span>
						<span className="truncate text-[11px] text-muted-foreground">{savedGame.texto}</span>
					</div>
					<Button size="sm" disabled={savedGame.ocupado} onClick={savedGame.seguir}>
						<Icon icon="lucide:play" />
						{t("Resume")}
					</Button>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Discard")}
						onClick={savedGame.descartar}
					>
						<Icon icon="lucide:trash-2" />
					</Button>
				</div>
			)}
			<div
				className={cn("flex min-w-0 items-center gap-1.5", side && "flex-wrap")}
				data-tutorial="mesa-lista"
			>
				<div className="flex min-w-0 flex-[4] basis-0">
					<Dropdown
						valor={format}
						onChange={(v) => onFormat(v as Format)}
						opciones={formats}
						etiqueta={t("Format")}
					/>
				</div>
				{/* Sideways it goes in its own row: there is height to spare and the name reads in full. */}
				<div className={cn("flex min-w-0 flex-[5] basis-0", side && "order-last basis-full")}>
					{!lists ? (
						<Dropdown valor="" onChange={() => {}} opciones={[]} etiqueta="" desactivado />
					) : noListAtAll ? (
						<Button variant="outline" className="h-10 w-full min-w-0 flex-1" onClick={onNewList}>
							<Icon icon="lucide:plus" />
							<span className="truncate">{t("New list…")}</span>
						</Button>
					) : (
						<Dropdown
							valor={listId ?? WHOLE_DECK}
							onChange={(v) => onList(v === WHOLE_DECK ? null : v)}
							etiqueta={t("Game list")}
							// Creating and editing lists, at the end of the dropdown itself: without another
							// button beside it, the chosen list fits whole.
							acciones={[
								{
									valor: ":nueva",
									etiqueta: t("New list…"),
									icono: "lucide:plus",
									hacer: onNewList,
								},
								...(listId
									? [
											{
												valor: ":editar",
												etiqueta: t("Edit…"),
												icono: "lucide:pencil",
												hacer: onEditList,
											},
										]
									: []),
							]}
							opciones={[
								...(requiresList
									? []
									: [
											{
												valor: WHOLE_DECK,
												etiqueta: t("Whole deck ({n})", { n: lists.cuentan }),
											},
										]),
								...lists.listas.map((l) => ({ valor: l.id, etiqueta: l.nombre })),
							]}
						/>
					)}
				</div>
				<Button
					size="icon-sm"
					variant="outline"
					onClick={() => onOpenChange(true)}
					aria-label={t("Options")}
					className="size-10 shrink-0"
				>
					<Icon icon="lucide:sliders-horizontal" />
				</Button>
			</div>
			{noList && lists && (
				<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
					<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
					{t(
						"This deck has {n} cards and Commander is played with 100: make a list with the commander and 99 more.",
						{ n: lists.cuentan },
					)}
				</p>
			)}
		</div>
	);
	return (
		<aside
			className={cn(
				"flex min-h-0 min-w-0 shrink-0 flex-col gap-1.5 bg-background p-2",
				side ? "w-80 border-l" : "w-full border-t",
			)}
		>
			{extra}
			{side ? (
				// Sideways there is no height for everything: the fields scroll and the buttons do not.
				<ScrollArea className="-mx-2 min-h-0 flex-1">
					<div className="px-2">{fields}</div>
				</ScrollArea>
			) : (
				fields
			)}
			{buttons}
			<MenuSheet abierta={areOpen} onCerrar={() => onOpenChange(false)} titulo={t("Game options")}>
				<Row etiqueta={t("Your name")}>
					<Input
						value={name}
						onChange={(e) => onName(e.target.value)}
						placeholder={t("Player")}
						maxLength={MAX_NAME_LENGTH}
						className="h-10 w-44 text-sm"
					/>
				</Row>
				{options}
			</MenuSheet>
		</aside>
	);
}

/** A dropdown spanning its whole cell and a finger's height. */
function Dropdown({
	valor: value,
	onChange,
	opciones: options,
	etiqueta: label,
	desactivado: disabled,
	acciones: actions = [],
}: {
	valor: string;
	onChange: (v: string) => void;
	opciones: { valor: string; etiqueta: string }[];
	etiqueta: string;
	desactivado?: boolean;
	/** Rows that do something instead of being chosen (the value does not change). */
	acciones?: { valor: string; etiqueta: string; icono: string; hacer: () => void }[];
}) {
	const choose = (v: string) => {
		const action = actions.find((a) => a.valor === v);
		if (action) action.hacer();
		else onChange(v);
	};
	return (
		<Select value={value} onValueChange={choose} disabled={disabled}>
			<SelectTrigger
				className="h-10 w-full min-w-0 px-2.5 text-sm [&_[data-slot=select-value]]:block [&_[data-slot=select-value]]:truncate"
				aria-label={label}
			>
				<SelectValue />
			</SelectTrigger>
			<SelectContent>
				{options.map((o) => (
					<SelectItem key={o.valor} value={o.valor} className="text-sm">
						{o.etiqueta}
					</SelectItem>
				))}
				{actions.length > 0 && <SelectSeparator />}
				{actions.map((a) => (
					<SelectItem key={a.valor} value={a.valor} className="text-sm">
						<Icon icon={a.icono} />
						{a.etiqueta}
					</SelectItem>
				))}
			</SelectContent>
		</Select>
	);
}
