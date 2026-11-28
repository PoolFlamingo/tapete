import { useEffect, useMemo, useState } from "react";
import type { DeckDetails } from "@/bindings/DeckDetails";
import type { DeckSummary } from "@/bindings/DeckSummary";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useVisible } from "@/features/preview/visibility";
import { useFormFactor } from "@/lib/form-factor";
import { thumbnailUrl } from "@/lib/image-url";
import { useLongPress } from "@/lib/long-press";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { DeckContextMenu, DeckMenuButton } from "./deck-menu";
import { COVER_WIDTH, useDeckSelection } from "./grid-view";
import { columnsThatFit, type ListColumn, type ListOptions, listTemplate } from "./layout";
import type { SortOrder } from "./organize";
import {
	ColorIdentityPips,
	DECK_KINDS,
	LanguageNames,
	TagChips,
	useDateFormat,
	useMoney,
	useTimeAgo,
} from "./parts";
import { ascendingByDefault, usePrefs } from "./preferences";
import { useLibrary } from "./store";

type ListViewColumn = ListColumn & {
	titulo: string;
	orden?: SortOrder;
	derecha?: boolean;
};

/** Las columnas de la lista. `orden`: por dónde ordena pulsar su cabecera. */
const COLUMNS: ListViewColumn[] = [
	{ id: "nombre", titulo: markForTranslation("Nombre"), px: 240, orden: "nombre", movil: true },
	{ id: "colores", titulo: markForTranslation("Colores"), px: 96, orden: "colores" },
	{ id: "clase", titulo: markForTranslation("Clase"), px: 104, quitar: 5 },
	{
		id: "cartas",
		titulo: markForTranslation("Cartas"),
		px: 64,
		orden: "cartas",
		derecha: true,
		movil: true,
	},
	{
		id: "coste",
		titulo: markForTranslation("Coste medio"),
		px: 96,
		orden: "coste",
		derecha: true,
		quitar: 4,
	},
	{
		id: "precio",
		titulo: markForTranslation("Precio"),
		px: 80,
		orden: "precio",
		derecha: true,
		quitar: 6,
	},
	{ id: "idioma", titulo: markForTranslation("Idioma"), px: 120, quitar: 2 },
	{ id: "propias", titulo: markForTranslation("Propias"), px: 64, quitar: 1 },
	{ id: "modificado", titulo: markForTranslation("Modificado"), px: 112, orden: "modificado" },
	{ id: "abierto", titulo: markForTranslation("Abierto"), px: 112, orden: "abierto", quitar: 3 },
];

export function ListView({ decks }: { decks: DeckSummary[] }) {
	// Las columnas que caben: según el ancho de la lista.
	const [width, setWidth] = useState(1200);
	const [el, setEl] = useState<HTMLDivElement | null>(null);
	useEffect(() => {
		if (!el) return;
		const ro = new ResizeObserver(() => setWidth(el.clientWidth));
		ro.observe(el);
		setWidth(el.clientWidth);
		return () => ro.disconnect();
	}, [el]);
	const { casillas: checkboxes } = useDeckSelection();
	const { tamano: size, tactil: touch } = useFormFactor();
	const mobile = size === "movil";
	const o = useMemo<ListOptions>(
		() => ({ casillas: checkboxes, movil: mobile, tactil: touch }),
		[checkboxes, mobile, touch],
	);
	const cols = useMemo(() => columnsThatFit(COLUMNS, width, o), [width, o]);
	return (
		<div ref={setEl} className="min-w-0 rounded-lg border bg-card/40">
			<ListHeader decks={decks} cols={cols} o={o} />
			<div className="divide-y">
				{decks.map((d) => (
					<GameRow key={d.id} deck={d} cols={cols} o={o} />
				))}
			</div>
		</div>
	);
}

function ListHeader({
	decks,
	cols,
	o,
}: {
	decks: DeckSummary[];
	cols: ListViewColumn[];
	o: ListOptions;
}) {
	const { t } = useLang();
	const sel = useDeckSelection();
	const { orden: order, ascendente: ascending, poner: update } = usePrefs();
	const all = decks.length > 0 && decks.every((d) => sel.seleccion.includes(d.id));
	const some = decks.some((d) => sel.seleccion.includes(d.id));
	return (
		<div
			className="grid items-center gap-3 rounded-t-lg border-b bg-card px-2 py-1.5 text-[10px] font-semibold tracking-wide text-muted-foreground uppercase [&>*]:min-w-0"
			style={{ gridTemplateColumns: listTemplate(cols, o) }}
		>
			{sel.casillas && (
				<Checkbox
					checked={all ? true : some ? "indeterminate" : false}
					onCheckedChange={() =>
						sel.marcar(
							decks.map((d) => d.id),
							!all,
						)
					}
					aria-label={t("Seleccionar todos")}
				/>
			)}
			<span />
			{cols.map((c) => (
				<div key={c.id} className={cn("flex", c.derecha && "justify-end")}>
					{c.orden ? (
						<button
							type="button"
							className={cn(
								"inline-flex min-w-0 items-center gap-0.5 whitespace-nowrap uppercase hover:text-foreground",
								order === c.orden && "text-foreground",
							)}
							onClick={() => {
								const o = c.orden;
								if (!o) return;
								update(
									order === o
										? { ascendente: !ascending }
										: { orden: o, ascendente: ascendingByDefault(o) },
								);
							}}
						>
							{t(c.titulo)}
							{order === c.orden &&
								(ascending ? (
									<Icon icon="lucide:arrow-up" className="size-3" />
								) : (
									<Icon icon="lucide:arrow-down" className="size-3" />
								))}
						</button>
					) : (
						<span className="truncate">{t(c.titulo)}</span>
					)}
				</div>
			))}
			<span />
		</div>
	);
}

function GameRow({
	deck: d,
	cols,
	o,
}: {
	deck: DeckSummary;
	cols: ListViewColumn[];
	o: ListOptions;
}) {
	const { t } = useLang();
	const deckName = useDeckName();
	const sel = useDeckSelection();
	const det = useLibrary((s) => s.detalles[d.id]);
	const tags = useLibrary((s) => s.etiquetas);
	const formatDate = useDateFormat();
	const timeAgo = useTimeAgo();
	const [ref, setRef] = useState<HTMLDivElement | null>(null);
	const visible = useVisible(ref);
	const selected = sel.seleccion.includes(d.id);
	// Con el dedo y casillas, mantener pulsado elige la fila (el menú es el «⋯»).
	const selectsOnHold = o.tactil && sel.casillas && !!sel.entrarSeleccion;
	const longPress = useLongPress(() => sel.entrarSeleccion?.(d.id));
	const cell = (id: string) => {
		switch (id) {
			case "nombre":
				return (
					<div className="flex min-w-0 flex-col gap-0.5">
						<div className="flex min-w-0 items-center gap-1">
							{d.pinned && (
								<Icon
									icon="lucide:star"
									className="size-3 shrink-0 fill-amber-400 text-amber-500"
								/>
							)}
							<button
								type="button"
								onClick={(e) => sel.pulsar(d.id, e)}
								className="truncate text-left font-semibold hover:underline"
							>
								{deckName(d.name)}
							</button>
							{d.notes && (
								<WithTooltip content={<span className="whitespace-pre-line">{d.notes}</span>}>
									<Icon
										icon="lucide:sticky-note"
										className="size-3 shrink-0 text-muted-foreground"
									/>
								</WithTooltip>
							)}
						</div>
						<div className="flex min-w-0 items-center gap-1.5">
							{o.movil && det && det.deckSize > 0 && (
								<ColorIdentityPips colores={det.colorIdentity} />
							)}
							{d.coverName && (
								<span className="truncate text-[10px] text-muted-foreground">{d.coverName}</span>
							)}
							<TagChips ids={d.tags} etiquetas={tags} max={4} className="flex-nowrap" />
						</div>
					</div>
				);
			case "colores":
				if (!det) return <Loading />;
				return det.deckSize > 0 ? (
					<ColorIdentityPips colores={det.colorIdentity} />
				) : (
					<EmptyLibrary />
				);
			case "clase":
				if (det?.deckSize === 0) return <EmptyLibrary />;
				return det ? (
					<span className="truncate">
						{t(DECK_KINDS[det.kind])}
						{det.bracket !== null && (
							<WithTooltip content={t("Bracket mínimo que permiten las cartas")}>
								<span className="ml-1 text-muted-foreground">B{det.bracket}</span>
							</WithTooltip>
						)}
					</span>
				) : (
					<Loading />
				);
			case "cartas":
				return (
					<div className="flex flex-col items-end font-mono tabular-nums">
						<span>{det ? det.deckSize : d.cardCount}</span>
						{det && det.tokens > 0 && (
							<span className="text-[10px] text-muted-foreground">
								{t("+{n} fichas", { n: det.tokens })}
							</span>
						)}
					</div>
				);
			case "coste":
				return det ? <Cost det={det} /> : <Loading />;
			case "precio":
				return det ? <Price det={det} /> : <Loading />;
			case "idioma":
				return det || d.langOverride ? <LanguageNames deck={d} det={det} /> : <Loading />;
			case "propias":
				return det ? <CustomCount det={det} /> : <Loading />;
			case "modificado":
				return (
					<WithTooltip content={formatDate(d.updatedAt)}>
						<span className="truncate text-muted-foreground">{timeAgo(d.updatedAt)}</span>
					</WithTooltip>
				);
			case "abierto":
				return (
					<WithTooltip content={d.openedAt ? formatDate(d.openedAt) : null}>
						<span className="truncate text-muted-foreground">{timeAgo(d.openedAt)}</span>
					</WithTooltip>
				);
		}
		return null;
	};
	return (
		<DeckContextMenu deck={d} deshabilitado={selectsOnHold}>
			<div
				ref={setRef}
				{...(selectsOnHold ? longPress : {})}
				data-pulsacion-larga={selectsOnHold ? "" : undefined}
				onDoubleClick={() => (sel.alDobleClic ?? sel.abrir)(d.id)}
				className={cn(
					"group grid items-center gap-3 px-2 py-1.5 text-xs hover:bg-accent/50 [&>*]:min-w-0",
					selected && "bg-primary/10 hover:bg-primary/15",
					d.id === sel.abierto && "shadow-[inset_3px_0_0_var(--primary)]",
				)}
				style={{ gridTemplateColumns: listTemplate(cols, o) }}
			>
				{sel.casillas && (
					<Checkbox
						checked={selected}
						onClick={(e) => {
							e.preventDefault();
							sel.alternar(d.id, e);
						}}
						aria-label={t("Seleccionar")}
					/>
				)}
				<button
					type="button"
					onClick={(e) => sel.pulsar(d.id, e)}
					className="flex aspect-[63/88] w-8 items-center justify-center overflow-hidden rounded-[3px] bg-muted"
				>
					{d.thumbnail && visible ? (
						<img
							src={thumbnailUrl(d.thumbnail, COVER_WIDTH, 146)}
							alt=""
							loading="lazy"
							draggable={false}
							className="size-full object-cover"
						/>
					) : (
						<Icon icon="lucide:layers" className="size-3.5 text-muted-foreground" />
					)}
				</button>
				{cols.map((c) => (
					<div key={c.id} className={cn("flex min-w-0", c.derecha && "justify-end")}>
						{cell(c.id)}
					</div>
				))}
				<DeckMenuButton deck={d}>
					<Button size="icon-xs" variant="ghost" aria-label={t("Más acciones")}>
						<Icon icon="lucide:more-horizontal" />
					</Button>
				</DeckMenuButton>
			</div>
		</DeckContextMenu>
	);
}

function Loading() {
	return <span className="h-2 w-8 animate-pulse rounded bg-muted" />;
}

function Cost({ det }: { det: DeckDetails }) {
	const nonLands = det.deckSize - det.lands - det.unknown;
	return <span>{nonLands > 0 ? det.averageCmc.toFixed(2) : "—"}</span>;
}

function Price({ det }: { det: DeckDetails }) {
	const { t } = useLang();
	const money = useMoney();
	const text =
		det.priceEur !== null
			? money(det.priceEur)
			: det.priceUsd !== null
				? money(det.priceUsd, "USD")
				: "—";
	return det.unknown > 0 && text !== "—" ? (
		<WithTooltip content={t("Sin contar {n} cartas sin datos de Scryfall", { n: det.unknown })}>
			<span>≈ {text}</span>
		</WithTooltip>
	) : (
		<span>{text}</span>
	);
}

/** Imágenes propias (vinculadas) y cartas diseñadas. */
function CustomCount({ det }: { det: DeckDetails }) {
	const { t } = useLang();
	if (det.custom === 0 && det.designed === 0)
		return <span className="text-muted-foreground">—</span>;
	return (
		<WithTooltip
			content={
				<div className="flex flex-col gap-0.5">
					<span>
						{t("Imágenes propias: {n} ({v} vinculadas)", { n: det.custom, v: det.customLinked })}
					</span>
					<span>{t("Diseñadas: {n} ({l} listas)", { n: det.designed, l: det.designedReady })}</span>
				</div>
			}
		>
			<span className="truncate font-mono tabular-nums">
				{det.custom > 0 && `${det.custom}`}
				{det.designed > 0 && (
					<span className="ml-1 inline-flex items-center gap-0.5 text-primary">
						<Icon icon="lucide:pencil" className="size-2.5" />
						{det.designed}
					</span>
				)}
			</span>
		</WithTooltip>
	);
}

/** Una celda sin dato (un deck vacío). */
function EmptyLibrary() {
	return <span className="text-muted-foreground">—</span>;
}
