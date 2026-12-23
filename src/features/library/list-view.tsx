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
	ExperimentalMark,
	LanguageNames,
	TagChips,
	useDateFormat,
	useMoney,
	useTimeAgo,
} from "./parts";
import { ascendingByDefault, usePrefs } from "./preferences";
import { useLibrary } from "./store";

type ListViewColumn = ListColumn & {
	title: string;
	sort?: SortOrder;
	right?: boolean;
};

/** The list columns. `sort`: what pressing its header sorts by. */
const COLUMNS: ListViewColumn[] = [
	{ id: "name", title: markForTranslation("Name"), px: 240, sort: "name", mobile: true },
	{ id: "colors", title: markForTranslation("Colours"), px: 96, sort: "colors" },
	{ id: "kind", title: markForTranslation("Class"), px: 104, remove: 5 },
	{
		id: "cards",
		title: markForTranslation("Cards"),
		px: 64,
		sort: "cards",
		right: true,
		mobile: true,
	},
	{
		id: "cost",
		title: markForTranslation("Average cost"),
		px: 96,
		sort: "cost",
		right: true,
		remove: 4,
	},
	{
		id: "price",
		title: markForTranslation("Price"),
		px: 80,
		sort: "price",
		right: true,
		remove: 6,
	},
	{ id: "language", title: markForTranslation("Language"), px: 120, remove: 2 },
	{ id: "custom", title: markForTranslation("Custom##own cards"), px: 64, remove: 1 },
	{ id: "modified", title: markForTranslation("Modified"), px: 112, sort: "modified" },
	{ id: "opened", title: markForTranslation("Opened"), px: 112, sort: "opened", remove: 3 },
];

export function ListView({ decks }: { decks: DeckSummary[] }) {
	// The columns that fit: according to the list width.
	const [width, setWidth] = useState(1200);
	const [el, setEl] = useState<HTMLDivElement | null>(null);
	useEffect(() => {
		if (!el) return;
		const ro = new ResizeObserver(() => setWidth(el.clientWidth));
		ro.observe(el);
		setWidth(el.clientWidth);
		return () => ro.disconnect();
	}, [el]);
	const { checkboxes } = useDeckSelection();
	const { size, touch } = useFormFactor();
	const mobile = size === "phone";
	const o = useMemo<ListOptions>(
		() => ({ checkboxes: checkboxes, mobile: mobile, touch: touch }),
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
	const { sort: order, ascending, set: update } = usePrefs();
	const all = decks.length > 0 && decks.every((d) => sel.selection.includes(d.id));
	const some = decks.some((d) => sel.selection.includes(d.id));
	return (
		<div
			className="grid items-center gap-3 rounded-t-lg border-b bg-card px-2 py-1.5 text-[10px] font-semibold tracking-wide text-muted-foreground uppercase [&>*]:min-w-0"
			style={{ gridTemplateColumns: listTemplate(cols, o) }}
		>
			{sel.checkboxes && (
				<Checkbox
					checked={all ? true : some ? "indeterminate" : false}
					onCheckedChange={() =>
						sel.toggleMark(
							decks.map((d) => d.id),
							!all,
						)
					}
					aria-label={t("Select all")}
				/>
			)}
			<span />
			{cols.map((c) => (
				<div key={c.id} className={cn("flex", c.right && "justify-end")}>
					{c.sort ? (
						<button
							type="button"
							className={cn(
								"inline-flex min-w-0 items-center gap-0.5 whitespace-nowrap uppercase hover:text-foreground",
								order === c.sort && "text-foreground",
							)}
							onClick={() => {
								const o = c.sort;
								if (!o) return;
								update(
									order === o
										? { ascending: !ascending }
										: { sort: o, ascending: ascendingByDefault(o) },
								);
							}}
						>
							{t(c.title)}
							{order === c.sort &&
								(ascending ? (
									<Icon icon="lucide:arrow-up" className="size-3" />
								) : (
									<Icon icon="lucide:arrow-down" className="size-3" />
								))}
						</button>
					) : (
						<span className="truncate">{t(c.title)}</span>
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
	const det = useLibrary((s) => s.details[d.id]);
	const tags = useLibrary((s) => s.tags);
	const formatDate = useDateFormat();
	const timeAgo = useTimeAgo();
	const [ref, setRef] = useState<HTMLDivElement | null>(null);
	const visible = useVisible(ref);
	const selected = sel.selection.includes(d.id);
	// With a finger and checkboxes, long-pressing selects the row (the menu is the “⋯”).
	const selectsOnHold = o.touch && sel.checkboxes && !!sel.enterSelection;
	const longPress = useLongPress(() => sel.enterSelection?.(d.id));
	const cell = (id: string) => {
		switch (id) {
			case "name":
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
								onClick={(e) => sel.press(d.id, e)}
								className="truncate text-left font-semibold hover:underline"
							>
								{deckName(d.name)}
							</button>
							{d.experimental && <ExperimentalMark />}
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
							{o.mobile && det && det.deckSize > 0 && (
								<ColorIdentityPips colors={det.colorIdentity} />
							)}
							{d.coverName && (
								<span className="truncate text-[10px] text-muted-foreground">{d.coverName}</span>
							)}
							<TagChips ids={d.tags} tags={tags} max={4} className="flex-nowrap" />
						</div>
					</div>
				);
			case "colors":
				if (!det) return <Loading />;
				return det.deckSize > 0 ? (
					<ColorIdentityPips colors={det.colorIdentity} />
				) : (
					<EmptyLibrary />
				);
			case "kind":
				if (det?.deckSize === 0) return <EmptyLibrary />;
				return det ? (
					<span className="truncate">
						{t(DECK_KINDS[det.kind])}
						{det.bracket !== null && (
							<WithTooltip content={t("Lowest bracket the cards allow")}>
								<span className="ml-1 text-muted-foreground">B{det.bracket}</span>
							</WithTooltip>
						)}
					</span>
				) : (
					<Loading />
				);
			case "cards":
				return (
					<div className="flex flex-col items-end font-mono tabular-nums">
						<span>{det ? det.deckSize : d.cardCount}</span>
						{det && det.tokens > 0 && (
							<span className="text-[10px] text-muted-foreground">
								{t("+{n} tokens", { n: det.tokens })}
							</span>
						)}
					</div>
				);
			case "cost":
				return det ? <Cost det={det} /> : <Loading />;
			case "price":
				return det ? <Price det={det} /> : <Loading />;
			case "language":
				return det || d.langOverride ? <LanguageNames deck={d} det={det} /> : <Loading />;
			case "custom":
				return det ? <CustomCount det={det} /> : <Loading />;
			case "modified":
				return (
					<WithTooltip content={formatDate(d.updatedAt)}>
						<span className="truncate text-muted-foreground">{timeAgo(d.updatedAt)}</span>
					</WithTooltip>
				);
			case "opened":
				return (
					<WithTooltip content={d.openedAt ? formatDate(d.openedAt) : null}>
						<span className="truncate text-muted-foreground">{timeAgo(d.openedAt)}</span>
					</WithTooltip>
				);
		}
		return null;
	};
	return (
		<DeckContextMenu deck={d} disabled={selectsOnHold}>
			<div
				ref={setRef}
				{...(selectsOnHold ? longPress : {})}
				data-long-press={selectsOnHold ? "" : undefined}
				onDoubleClick={() => (sel.onDoubleClick ?? sel.open)(d.id)}
				className={cn(
					"group grid items-center gap-3 px-2 py-1.5 text-xs hover:bg-accent/50 [&>*]:min-w-0",
					selected && "bg-primary/10 hover:bg-primary/15",
					d.id === sel.isOpen && "shadow-[inset_3px_0_0_var(--primary)]",
				)}
				style={{ gridTemplateColumns: listTemplate(cols, o) }}
			>
				{sel.checkboxes && (
					<Checkbox
						checked={selected}
						onClick={(e) => {
							e.preventDefault();
							sel.toggle(d.id, e);
						}}
						aria-label={t("Select")}
					/>
				)}
				<button
					type="button"
					onClick={(e) => sel.press(d.id, e)}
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
					<div key={c.id} className={cn("flex min-w-0", c.right && "justify-end")}>
						{cell(c.id)}
					</div>
				))}
				<DeckMenuButton deck={d}>
					<Button size="icon-xs" variant="ghost" aria-label={t("More actions")}>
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
		<WithTooltip content={t("Not counting {n} cards without Scryfall data", { n: det.unknown })}>
			<span>≈ {text}</span>
		</WithTooltip>
	) : (
		<span>{text}</span>
	);
}

/** Custom images (linked) and designed cards. */
function CustomCount({ det }: { det: DeckDetails }) {
	const { t } = useLang();
	if (det.custom === 0 && det.designed === 0)
		return <span className="text-muted-foreground">—</span>;
	return (
		<WithTooltip
			content={
				<div className="flex flex-col gap-0.5">
					<span>
						{t("Custom images: {n} ({linked} linked)", { n: det.custom, linked: det.customLinked })}
					</span>
					<span>
						{t("Designed: {n} ({ready} ready)", { n: det.designed, ready: det.designedReady })}
					</span>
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

/** A cell with no data (an empty deck). */
function EmptyLibrary() {
	return <span className="text-muted-foreground">—</span>;
}
