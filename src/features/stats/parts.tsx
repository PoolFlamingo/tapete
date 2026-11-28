import { useState } from "react";
import type { CardCount } from "@/bindings/CardCount";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TouchHelp } from "@/components/touch-help";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { WithHelp } from "@/components/with-help";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";

/** Piezas comunes de las pestañas de estadísticas. */

/** Selecciona esas copias en la vista previa y cierra las estadísticas. */
export function selectInDeck(ids: string[], text: string) {
	if (ids.length === 0) return;
	const ui = useUi.getState();
	ui.seleccionar(ids, ids[0]);
	ui.abrir(null);
	ui.anunciar(text);
}

export function percent(p: number, decimals = 1) {
	return `${(p * 100).toFixed(decimals)} %`;
}

export function StatFigure({
	titulo: title,
	valor: value,
	nota: note,
	ayuda: help,
	className,
}: {
	titulo: string;
	valor: string;
	nota?: string;
	ayuda?: string;
	className?: string;
}) {
	const card = (
		<div
			className={cn("rounded-lg border bg-card p-2.5", help && "relative cursor-help", className)}
		>
			{/* En táctil el tooltip no sale: el «ⓘ» en la esquina abre la misma explicación. */}
			{help && <TouchHelp className="absolute top-0 right-0">{help}</TouchHelp>}
			<div className="truncate text-[10px] font-semibold tracking-wider text-muted-foreground uppercase">
				{title}
			</div>
			<div className="text-lg leading-tight font-semibold tabular-nums">{value}</div>
			{note && <div className="line-clamp-2 text-[10px] text-muted-foreground">{note}</div>}
		</div>
	);
	return help ? <WithTooltip content={help}>{card}</WithTooltip> : card;
}

export function FilterBlock({
	titulo: title,
	extra,
	children,
	className,
}: {
	titulo: string;
	extra?: React.ReactNode;
	children: React.ReactNode;
	className?: string;
}) {
	return (
		<section className={cn("flex min-w-0 flex-col gap-2 rounded-lg border p-2.5", className)}>
			<div className="flex min-h-5 items-center justify-between gap-2">
				<h3 className="text-[11px] font-semibold tracking-wider text-muted-foreground uppercase">
					{title}
				</h3>
				{extra}
			</div>
			{children}
		</section>
	);
}

export type ListRow = { k: string; n: number; txt: string; clase?: string; detalle?: string };

/** Barras horizontales: una fila por clave, proporcionales a la mayor. */
export function FriendList({
	filas: rows,
	ancho: width = "7rem",
	formato: format = (n: number) => String(n),
	vacio: emptyText,
}: {
	filas: ListRow[];
	ancho?: string;
	formato?: (n: number) => string;
	vacio?: string;
}) {
	const max = Math.max(1, ...rows.map((f) => f.n));
	if (rows.length === 0 && emptyText) {
		return <p className="text-[11px] text-muted-foreground">{emptyText}</p>;
	}
	return (
		<div className="flex flex-col gap-1">
			{rows.map((f) => {
				const row = (
					<div
						key={f.k}
						className="grid items-center gap-2 text-xs"
						style={{ gridTemplateColumns: `${width} 1fr 3.5rem` }}
					>
						<span className="flex min-w-0 items-center gap-1">
							<span className="truncate">{f.txt}</span>
							{f.detalle && <TouchHelp>{f.detalle}</TouchHelp>}
						</span>
						<div className="h-2 overflow-hidden rounded-full bg-muted">
							<div
								className={cn("h-full rounded-full", f.clase ?? "bg-primary")}
								style={{ width: `${(f.n / max) * 100}%` }}
							/>
						</div>
						<span className="text-right font-mono text-[11px] tabular-nums">{format(f.n)}</span>
					</div>
				);
				return f.detalle ? (
					<WithTooltip key={f.k} content={f.detalle}>
						{row}
					</WithTooltip>
				) : (
					row
				);
			})}
		</div>
	);
}

/** Lista de cartas con sus copias, plegable, y un botón para seleccionarlas. */
export function CardList({
	titulo: title,
	cartas: cards,
	ayuda: help,
	abiertaAlPrincipio: openAtStart = false,
	clase: className,
}: {
	titulo: string;
	cartas: CardCount[];
	ayuda?: string;
	abiertaAlPrincipio?: boolean;
	clase?: string;
}) {
	const { t } = useLang();
	const [isOpen, setIsOpen] = useState(openAtStart);
	const total = cards.reduce((s, c) => s + c.count, 0);
	const ids = cards.flatMap((c) => c.ids);
	const header = (
		<button
			type="button"
			onClick={() => setIsOpen((a) => !a)}
			disabled={cards.length === 0}
			className="flex min-w-0 flex-1 items-center gap-1.5 text-left text-xs disabled:opacity-50"
		>
			<Icon
				icon="lucide:chevron-right"
				className={cn("size-3.5 shrink-0 transition-transform", isOpen && "rotate-90")}
			/>
			{className && <span className={cn("size-2.5 shrink-0 rounded-[3px]", className)} />}
			<span className="truncate font-medium">{title}</span>
			<span className="ml-auto font-mono text-[11px] tabular-nums text-muted-foreground">
				{total}
			</span>
		</button>
	);
	return (
		<div className="flex flex-col">
			<div className="flex items-center gap-1">
				{help ? (
					<WithHelp content={help} className="[[data-tactil]_&]:min-w-0 [[data-tactil]_&]:flex-1">
						{header}
					</WithHelp>
				) : (
					header
				)}
				<WithTooltip content={t("Seleccionar estas cartas en el deck")}>
					<Button
						size="icon-xs"
						variant="ghost"
						disabled={ids.length === 0}
						aria-label={t("Seleccionar estas cartas en el deck")}
						onClick={() =>
							selectInDeck(ids, t("{n} cartas seleccionadas: {f}", { n: ids.length, f: title }))
						}
					>
						<Icon icon="lucide:mouse-pointer-click" />
					</Button>
				</WithTooltip>
			</div>
			{isOpen && cards.length > 0 && (
				<ul className="mt-1 mb-1.5 ml-5 columns-1 gap-4 text-[11px] sm:columns-2">
					{cards.map((c) => (
						<li key={c.name} className="flex break-inside-avoid gap-1.5 py-px">
							<span className="w-5 shrink-0 text-right font-mono text-muted-foreground tabular-nums">
								{c.count}
							</span>
							<span className="truncate">{c.name}</span>
						</li>
					))}
				</ul>
			)}
		</div>
	);
}
