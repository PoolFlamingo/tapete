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

/** Common pieces of the statistics tabs. */

/** Selects those copies in the preview and closes the statistics. */
export function selectInDeck(ids: string[], text: string) {
	if (ids.length === 0) return;
	const ui = useUi.getState();
	ui.select(ids, ids[0]);
	ui.open(null);
	ui.announce(text);
}

export function percent(p: number, decimals = 1) {
	return `${(p * 100).toFixed(decimals)} %`;
}

export function StatFigure({
	title,
	value,
	note,
	help,
	className,
}: {
	title: string;
	value: string;
	note?: string;
	help?: string;
	className?: string;
}) {
	const card = (
		<div
			className={cn("rounded-lg border bg-card p-2.5", help && "relative cursor-help", className)}
		>
			{/* On touch the tooltip does not show: the “ⓘ” in the corner opens the same explanation. */}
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
	title,
	extra,
	children,
	className,
}: {
	title: string;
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

export type ListRow = { k: string; n: number; txt: string; className?: string; detail?: string };

/** Horizontal bars: one row per key, proportional to the largest. */
export function FriendList({
	rows,
	width = "7rem",
	format = (n: number) => String(n),
	empty: emptyText,
}: {
	rows: ListRow[];
	width?: string;
	format?: (n: number) => string;
	empty?: string;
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
							{f.detail && <TouchHelp>{f.detail}</TouchHelp>}
						</span>
						<div className="h-2 overflow-hidden rounded-full bg-muted">
							<div
								className={cn("h-full rounded-full", f.className ?? "bg-primary")}
								style={{ width: `${(f.n / max) * 100}%` }}
							/>
						</div>
						<span className="text-right font-mono text-[11px] tabular-nums">{format(f.n)}</span>
					</div>
				);
				return f.detail ? (
					<WithTooltip key={f.k} content={f.detail}>
						{row}
					</WithTooltip>
				) : (
					row
				);
			})}
		</div>
	);
}

/** List of cards with their copies, collapsible, and a button to select them. */
export function CardList({
	title,
	cards,
	help,
	openAtStart = false,
	className,
	selectable = true,
}: {
	title: string;
	cards: CardCount[];
	help?: string;
	openAtStart?: boolean;
	className?: string;
	/** Whether it offers to select those cards in the deck. */
	selectable?: boolean;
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
					<WithHelp content={help} className="[[data-touch]_&]:min-w-0 [[data-touch]_&]:flex-1">
						{header}
					</WithHelp>
				) : (
					header
				)}
				{selectable && (
					<WithTooltip content={t("Select these cards in the deck")}>
						<Button
							size="icon-xs"
							variant="ghost"
							disabled={ids.length === 0}
							aria-label={t("Select these cards in the deck")}
							onClick={() =>
								selectInDeck(
									ids,
									t("{n} cards selected: {filter}", { n: ids.length, filter: title }),
								)
							}
						>
							<Icon icon="lucide:mouse-pointer-click" />
						</Button>
					</WithTooltip>
				)}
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
