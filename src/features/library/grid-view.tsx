import { createContext, useContext, useState } from "react";
import type { DeckSummary } from "@/bindings/DeckSummary";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useVisible } from "@/features/preview/visibility";
import { useFormFactor } from "@/lib/form-factor";
import { NEUTRAL_EDITS, thumbnailUrl } from "@/lib/image-url";
import { useLongPress } from "@/lib/long-press";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { DeckContextMenu, DeckMenuButton } from "./deck-menu";
import { gridClasses } from "./layout";
import { ColorIdentityPips, DECK_KINDS, TagChips, useTimeAgo } from "./parts";
import { usePrefsSel } from "./preferences";
import { useLibrary } from "./store";

/** Neutral parameters for a deck's cover thumbnail. */
export const COVER_WIDTH = {
	edits: NEUTRAL_EDITS,
	edge: {
		enabled: false,
		mode: "contrastEdges" as const,
		amount: 0,
		widthPct: 0,
		autoDetect: false,
		applyScryfall: false,
		applyUploads: false,
		applyBacks: false,
	},
	back: false,
	bleedMm: 0,
	bleedMode: "clamp" as const,
	fillCorners: false,
	card: { widthMm: 63, heightMm: 88 },
};

/** The selection and what to do on pressing a deck: the screen provides it. */
export type DeckSelection = {
	seleccion: string[];
	/** The deck open right now in the Deck view. */
	abierto: string | null;
	/** Pressing: with Ctrl or Shift it selects; otherwise, it opens. */
	pulsar: (id: string, e: React.MouseEvent) => void;
	/** The checkbox: removes or adds (with Shift, the range from the last one). */
	alternar: (id: string, e?: React.MouseEvent) => void;
	/** Checks (or unchecks) several at once. */
	marcar: (ids: string[], enabled: boolean) => void;
	abrir: (id: string) => void;
	/**
	 * With a finger, long-pressing a deck enters selection mode with it selected (subsequent taps add
	 * or remove). Without this, there is none.
	 */
	entrarSeleccion?: (id: string) => void;
	/** With checkboxes several can be selected; without them (Play) only one is selected. */
	casillas: boolean;
	/** The double click, if it does something other than `abrir` (in the list, `abrir`). */
	alDobleClic?: (id: string) => void;
};

export const DeckSelectionContext = createContext<DeckSelection | null>(null);

export function useDeckSelection(): DeckSelection {
	const s = useContext(DeckSelectionContext);
	if (!s) throw new Error("DeckSelectionContext without a provider");
	return s;
}

export function GridView({ decks }: { decks: DeckSummary[] }) {
	const size = usePrefsSel((s) => s.tamano);
	const { tamano: format } = useFormFactor();
	return (
		<div className={cn("grid", gridClasses(format, size))}>
			{decks.map((d) => (
				<DeckTile key={d.id} deck={d} />
			))}
		</div>
	);
}

function DeckTile({ deck: d }: { deck: DeckSummary }) {
	const { t } = useLang();
	const deckName = useDeckName();
	const timeAgo = useTimeAgo();
	const sel = useDeckSelection();
	const det = useLibrary((s) => s.detalles[d.id]);
	const tags = useLibrary((s) => s.etiquetas);
	const size = usePrefsSel((s) => s.tamano);
	const [ref, setRef] = useState<HTMLDivElement | null>(null);
	const visible = useVisible(ref);
	const selected = sel.seleccion.includes(d.id);
	const hasSelection = sel.seleccion.length > 0;
	const { tactil: touch } = useFormFactor();
	// With a finger and checkboxes: long-pressing selects (one gesture per element; the menu is the
	// “⋯”). Without checkboxes (Play) the right-click menu stays.
	const selectsOnHold = touch && sel.casillas && !!sel.entrarSeleccion;
	const longPress = useLongPress(() => sel.entrarSeleccion?.(d.id));
	return (
		<DeckContextMenu deck={d} deshabilitado={selectsOnHold}>
			<div
				ref={setRef}
				{...(selectsOnHold ? longPress : {})}
				data-pulsacion-larga={selectsOnHold ? "" : undefined}
				className={cn(
					"group relative flex flex-col gap-2 rounded-xl border bg-card p-2.5 transition-shadow hover:shadow-md",
					d.id === sel.abierto && "ring-2 ring-primary",
					selected && "bg-primary/10 ring-2 ring-primary/70",
				)}
			>
				<button
					type="button"
					onClick={(e) => sel.pulsar(d.id, e)}
					onDoubleClick={sel.alDobleClic && (() => sel.alDobleClic?.(d.id))}
					className="relative aspect-[63/88] w-full overflow-hidden rounded-carta bg-muted"
				>
					{d.thumbnail && visible ? (
						<img
							src={thumbnailUrl(d.thumbnail, COVER_WIDTH, size === "l" ? 488 : 244)}
							alt=""
							loading="lazy"
							draggable={false}
							className="size-full object-cover transition-transform group-hover:scale-[1.02]"
						/>
					) : (
						<div className="flex size-full items-center justify-center text-muted-foreground">
							<Icon icon="lucide:layers" className="size-8" />
						</div>
					)}
				</button>
				{/* On top of the cover: checkbox and favorite. */}
				{sel.casillas && (
					<div
						className={cn(
							"absolute top-4 left-4 transition-opacity",
							hasSelection || selected ? "opacity-100" : "opacity-0 group-hover:opacity-100",
						)}
					>
						<Checkbox
							checked={selected}
							onClick={(e) => {
								e.preventDefault();
								sel.alternar(d.id, e);
							}}
							aria-label={t("Select")}
							className="bg-background/90 shadow"
						/>
					</div>
				)}
				<WithTooltip content={d.pinned ? t("Remove from favourites") : t("Add to favourites")}>
					<button
						type="button"
						onClick={() => void useLibrary.getState().favorito([d.id], !d.pinned)}
						className={cn(
							"absolute top-1.5 right-1.5 flex size-9 items-center justify-center transition-opacity",
							d.pinned
								? "opacity-100"
								: "opacity-0 group-hover:opacity-100 [[data-tactil]_&]:opacity-100",
						)}
						aria-label={d.pinned ? t("Remove from favourites") : t("Add to favourites")}
					>
						{/* The touch area is the button (≥ 2.5 rem with a finger); the visible circle is
								just this span, so that it does not grow with it. */}
						<span className="flex size-6 items-center justify-center rounded-full bg-background/80 shadow">
							<Icon
								icon="lucide:star"
								className={cn(
									"size-3.5",
									d.pinned ? "fill-amber-400 text-amber-500" : "text-muted-foreground",
								)}
							/>
						</span>
					</button>
				</WithTooltip>
				<div className="flex items-start gap-1">
					<div className="min-w-0 flex-1">
						<div className="flex items-center gap-1">
							<button
								type="button"
								onClick={(e) => sel.pulsar(d.id, e)}
								className="truncate text-left text-xs font-semibold hover:underline"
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
						<div className="truncate text-[10px] text-muted-foreground">
							{t("{n} cards", { n: d.cardCount })} · {timeAgo(d.updatedAt)}
						</div>
					</div>
					<DeckMenuButton deck={d}>
						<Button size="icon-xs" variant="ghost" aria-label={t("More actions")}>
							<Icon icon="lucide:more-horizontal" />
						</Button>
					</DeckMenuButton>
				</div>
				{((det && det.deckSize > 0) || d.tags.length > 0) && (
					<div className="flex min-w-0 flex-wrap items-center gap-1.5">
						{det && det.deckSize > 0 && (
							<>
								<ColorIdentityPips colores={det.colorIdentity} />
								{size !== "s" && (
									<span className="text-[10px] text-muted-foreground">
										{t(DECK_KINDS[det.kind])}
									</span>
								)}
							</>
						)}
						<TagChips ids={d.tags} etiquetas={tags} max={size === "s" ? 1 : 3} />
					</div>
				)}
			</div>
		</DeckContextMenu>
	);
}
