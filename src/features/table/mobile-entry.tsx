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

/** El valor del selector de listas para jugar con el deck entero (Radix no admite «»). */
export const WHOLE_DECK = "*";

/**
 * **El panel de empezar de «Jugar» en el móvil**: lo justo para empezar,
 * siempre a la vista (abajo de pie, a la derecha de lado) para que los decks
 * se queden con el resto de la pantalla. El formato y la lista van aquí; lo
 * demás (nombre, vidas, mulligan, ayudas, sparring, tapete) en la hoja
 * «Opciones», que es la misma lista de campos que en el escritorio.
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
	/** De lado (el móvil en horizontal): una columna a la derecha con scroll propio. */
	lado: boolean;
	/** Lo que va arriba del todo (volver a una partida en red). */
	extra?: ReactNode;
	guardada: { texto: string; seguir: () => void; descartar: () => void; ocupado: boolean } | null;
	nombre: string;
	onNombre: (v: string) => void;
	formato: Format;
	formatos: { valor: Format; etiqueta: string }[];
	onFormato: (f: Format) => void;
	/** Las listas del deck elegido (`null`: sin deck o aún no han llegado). */
	listas: DeckGameLists | null;
	listaId: string | null;
	onLista: (id: string | null) => void;
	pideLista: boolean;
	sinLista: boolean;
	onNuevaLista: () => void;
	onEditarLista: () => void;
	/** Los campos de la hoja «Opciones». */
	opciones: ReactNode;
	abiertas: boolean;
	onAbiertas: (v: boolean) => void;
	/** Los botones de empezar. */
	botones: ReactNode;
}) {
	const { t } = useLang();
	const noListAtAll = requiresList && (lists?.listas.length ?? 0) === 0;
	const fields = (
		<div className="flex flex-col gap-2">
			{savedGame && (
				<div className="flex min-w-0 items-center gap-2 rounded-lg border border-primary/40 bg-primary/5 py-1 pr-1 pl-2.5">
					<div className="flex min-w-0 flex-1 flex-col">
						<span className="truncate text-xs font-semibold">{t("Partida a medias")}</span>
						<span className="truncate text-[11px] text-muted-foreground">{savedGame.texto}</span>
					</div>
					<Button size="sm" disabled={savedGame.ocupado} onClick={savedGame.seguir}>
						<Icon icon="lucide:play" />
						{t("Seguir")}
					</Button>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Descartar")}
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
						etiqueta={t("Formato")}
					/>
				</div>
				{/* De lado va en su propia fila: hay alto de sobra y el nombre se lee entero. */}
				<div className={cn("flex min-w-0 flex-[5] basis-0", side && "order-last basis-full")}>
					{!lists ? (
						<Dropdown valor="" onChange={() => {}} opciones={[]} etiqueta="" desactivado />
					) : noListAtAll ? (
						<Button variant="outline" className="h-10 w-full min-w-0 flex-1" onClick={onNewList}>
							<Icon icon="lucide:plus" />
							<span className="truncate">{t("Nueva lista…")}</span>
						</Button>
					) : (
						<Dropdown
							valor={listId ?? WHOLE_DECK}
							onChange={(v) => onList(v === WHOLE_DECK ? null : v)}
							etiqueta={t("Lista para jugar")}
							// Crear y editar listas, al final del propio desplegable: sin otro
							// botón al lado, la lista elegida cabe entera.
							acciones={[
								{
									valor: ":nueva",
									etiqueta: t("Nueva lista…"),
									icono: "lucide:plus",
									hacer: onNewList,
								},
								...(listId
									? [
											{
												valor: ":editar",
												etiqueta: t("Editar…"),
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
												etiqueta: t("Todo el deck ({n})", { n: lists.cuentan }),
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
					aria-label={t("Opciones")}
					className="size-10 shrink-0"
				>
					<Icon icon="lucide:sliders-horizontal" />
				</Button>
			</div>
			{noList && lists && (
				<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
					<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
					{t(
						"Este deck tiene {n} cartas y en Commander se juega con 100: haz una lista con el comandante y 99 más.",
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
				// De lado no hay alto para todo: los campos se desplazan y los botones no.
				<ScrollArea className="-mx-2 min-h-0 flex-1">
					<div className="px-2">{fields}</div>
				</ScrollArea>
			) : (
				fields
			)}
			{buttons}
			<MenuSheet
				abierta={areOpen}
				onCerrar={() => onOpenChange(false)}
				titulo={t("Opciones de la partida")}
			>
				<Row etiqueta={t("Tu nombre")}>
					<Input
						value={name}
						onChange={(e) => onName(e.target.value)}
						placeholder={t("Jugador")}
						maxLength={MAX_NAME_LENGTH}
						className="h-10 w-44 text-sm"
					/>
				</Row>
				{options}
			</MenuSheet>
		</aside>
	);
}

/** Un desplegable a todo el ancho de su casilla y de la altura de un dedo. */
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
	/** Filas que hacen algo en vez de elegirse (el valor no cambia). */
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
