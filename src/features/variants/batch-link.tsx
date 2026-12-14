import { memo, useCallback, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { CardIdentify } from "@/bindings/CardIdentify";
import type { CardSummary } from "@/bindings/CardSummary";
import type { Confidence } from "@/bindings/Confidence";
import type { DeckCard } from "@/bindings/DeckCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField, type SelectOption } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { ScrollRootContext, useVisible } from "@/features/preview/visibility";
import { useCurrency } from "@/features/stats/currency";
import { encodeParams, NEUTRAL_EDITS, searchUrl, thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { EnlargeCards } from "./enlarge-cards";
import { customCardsByImage, isLinked, link } from "./link";

/**
 * **Batch link with Scryfall.** Rust reads (file name and, if asked, OCR of the card) and searches
 * each custom image; here what it proposed is reviewed and the checked ones are linked all at once.
 * The exact and probable ones come checked; the rest are corrected in the list or left unlinked.
 *
 * With cards selected it lets you choose between them and the whole deck (by default, whatever the
 * opener says: the multi-card menu, the selection; the panel button, the whole deck unless several
 * are selected). Copies with the same image go together (one row per image).
 */
export function BatchLinkDialog() {
	const dialog = useUi((s) => s.dialog);
	const isOpen = dialog?.kind === "batchLink";
	const ids = dialog?.kind === "batchLink" ? dialog.ids : undefined;
	const selectionOnly = dialog?.kind === "batchLink" && !!dialog.selectionOnly;
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().open(null)}>
			{isOpen && <Content ids={ids} selectionOnly={selectionOnly} />}
		</Dialog>
	);
}

type LinkRow = {
	card: DeckCard;
	result: CardIdentify | null;
	chosen: string | null;
	marked: boolean;
};

type Phase = "choose" | "reading" | "review" | "applying";

const NONE = "__none";

const CONFIDENCE: Record<Confidence, { text: string; className: string }> = {
	exact: { text: markForTranslation("Exact"), className: "bg-green-600/90 text-white" },
	probable: { text: markForTranslation("Probable"), className: "bg-amber-500/90 text-black" },
	none: { text: markForTranslation("No match"), className: "bg-muted text-muted-foreground" },
};

/** “~45 s”, “~3 min”. */
function remainingTime(
	seconds: number,
	t: (es: string, v?: Record<string, string | number>) => string,
) {
	if (!Number.isFinite(seconds) || seconds <= 0) return "";
	if (seconds < 60) return t("~{n} s left", { n: Math.max(1, Math.round(seconds)) });
	return t("~{n} min left", { n: Math.round(seconds / 60) });
}

function Content({ ids, selectionOnly }: { ids?: string[]; selectionOnly: boolean }) {
	const { t, message } = useLang();
	const fromDeck = useMemo(() => customCardsByImage(), []);
	const fromSelection = useMemo(() => (ids ? customCardsByImage(ids) : []), [ids]);
	// The selection only counts if it has some custom card.
	const hasSelection = fromSelection.length > 0;
	const [inSelection, setInSelection] = useState(hasSelection && selectionOnly);
	const customCards = inSelection ? fromSelection : fromDeck;
	const missing = useMemo(() => customCards.filter((c) => !isLinked(c)), [customCards]);
	const [choice, setScope] = useState<"missing" | "all">("missing");
	// “Only the missing ones” with none missing makes no sense.
	const scope = choice === "missing" && missing.length === 0 ? "all" : choice;
	const [ocr, setOcr] = useState(true);
	const [phase, setPhase] = useState<Phase>("choose");
	const [rows, setRows] = useState<LinkRow[]>([]);
	const [progress, setProgress] = useState({ done: 0, total: 0 });
	const [filter, setFilter] = useState<"all" | "review">("all");
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const [enlarged, setEnlarged] = useState<{ blob: string; original: CardSummary | null } | null>(
		null,
	);
	const enlarge = useCallback(
		(blob: string, original: CardSummary | null) => setEnlarged({ blob, original }),
		[],
	);
	const start = useRef(0);
	const jobId = useRef<number | null>(null);
	const stop = useRef(false);

	const chosenCards = scope === "missing" ? missing : customCards;

	const begin = async () => {
		const byBlob = new Map(chosenCards.map((c) => [c.front?.blob ?? "", c]));
		setRows([]);
		setProgress({ done: 0, total: chosenCards.length });
		setPhase("reading");
		start.current = performance.now();
		try {
			const { jobId: id, fin: end } = await runJob(
				"identify://progress",
				"identify://done",
				() =>
					call("identify_batch", {
						items: chosenCards.flatMap((c) =>
							c.front ? [{ blob: c.front.blob, hint: c.meta.name || null }] : [],
						),
						ocr,
						// On their cheapest printing, like a single link.
						currency: useCurrency.getState().currency,
					}),
				(p) => {
					setProgress({ done: p.done, total: p.total });
					const card = byBlob.get(p.blob);
					if (!card) return;
					const r = p.result;
					const sure = r?.confidence === "exact" || r?.confidence === "probable";
					setRows((fs) => [
						...fs,
						{ card: card, result: r, chosen: r?.best ?? null, marked: !!(sure && r?.best) },
					]);
				},
			);
			jobId.current = id;
			const d = await end;
			if (d.error && d.error.code !== "Cancelled") toast.error(message(d.error));
		} catch (e) {
			toast.error(message(e));
		} finally {
			jobId.current = null;
			setPhase("review");
		}
	};

	const cancelReading = () => {
		if (jobId.current !== null) void call("job_cancel", { jobId: jobId.current });
	};

	const toLink = rows.filter((f) => f.marked && f.chosen);
	const apply = async () => {
		setPhase("applying");
		stop.current = false;
		setProgress({ done: 0, total: toLink.length });
		let completed = 0;
		try {
			for (const f of toLink) {
				if (stop.current) break;
				if (f.chosen) {
					const c = f.result?.candidates.find((x) => x.id === f.chosen);
					await link(f.card.id, c ?? f.chosen, f.result?.footer?.language, f.result?.imagePrinting);
				}
				completed++;
				setProgress({ done: completed, total: toLink.length });
			}
			useUi.getState().announce(t("{n} custom cards linked", { n: completed }));
			useUi.getState().open(null);
		} catch (e) {
			toast.error(message(e));
			setPhase("review");
		}
	};

	const change = (blob: string, patch: Partial<LinkRow>) =>
		setRows((fs) => fs.map((f) => (f.card.front?.blob === blob ? { ...f, ...patch } : f)));

	const countOf = (c: Confidence) => rows.filter((f) => f.result?.confidence === c).length;
	const visibleItems = filter === "all" ? rows : rows.filter((f) => !f.marked);
	const seconds =
		progress.done > 0
			? ((performance.now() - start.current) / 1000 / progress.done) *
				(progress.total - progress.done)
			: Number.NaN;
	const working = phase === "reading" || phase === "applying";
	useCloseGuardState({ inProgress: working, unsaved: phase === "review" && rows.length > 0 });

	return (
		<AdaptiveDialog
			className="flex max-h-[90vh] flex-col sm:max-w-4xl"
			busy={working}
			onInterrupt={() => {
				cancelReading();
				stop.current = true;
			}}
			unsavedChanges={phase === "review" && rows.length > 0}
		>
			<DialogHeader>
				<DialogTitle>{t("Bulk link")}</DialogTitle>
				<DialogDescription>
					{inSelection
						? t("{n} distinct custom images among the selected cards.", {
								n: customCards.length,
							})
						: t("{n} distinct custom images in the deck.", { n: customCards.length })}
				</DialogDescription>
			</DialogHeader>

			{phase === "choose" && (
				<div className="flex flex-col gap-3">
					{hasSelection && (
						<ToggleGroup
							type="single"
							variant="outline"
							size="sm"
							value={inSelection ? "selection" : "deck"}
							onValueChange={(v) => v && setInSelection(v === "selection")}
							className="self-start"
						>
							<ToggleGroupItem value="deck" className="h-7 px-2.5 text-[11px]">
								{t("Whole deck ({n})", { n: fromDeck.length })}
							</ToggleGroupItem>
							<ToggleGroupItem value="selection" className="h-7 px-2.5 text-[11px]">
								{t("Selected only ({n})", { n: fromSelection.length })}
							</ToggleGroupItem>
						</ToggleGroup>
					)}
					<p className="text-xs font-medium">{t("Which cards do you want to read?")}</p>
					<div className="grid gap-2 sm:grid-cols-2">
						<Choice
							isActive={scope === "missing"}
							onClick={() => setScope("missing")}
							title={t("Only the missing ones")}
							detail={t("{n} not linked", { n: missing.length })}
							disabled={missing.length === 0}
						/>
						<Choice
							isActive={scope === "all"}
							onClick={() => setScope("all")}
							title={t("All of them again")}
							detail={t("{n} images, including the ones already linked", {
								n: customCards.length,
							})}
							disabled={customCards.length === 0}
						/>
					</div>
					<label className="flex items-center gap-2 text-xs">
						<Checkbox checked={ocr} onCheckedChange={(v) => setOcr(v === true)} />
						<Icon icon="lucide:scan-text" className="size-3.5" />
						{t("Read the whole card with OCR (more reliable, about 2 s per card)")}
					</label>
					<p className="text-[11px] text-muted-foreground">
						{ocr
							? t(
									"Without OCR only the file name is used. The first time, OCR downloads its models (about 12 MB).",
								)
							: t("Without OCR only the file name is used: it's fast, but less accurate.")}
					</p>
				</div>
			)}

			{(phase === "reading" || phase === "applying") && (
				<div className="flex flex-col gap-1.5">
					<div className="flex items-center gap-2 text-xs">
						<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-primary" />
						<span className="flex-1">
							{phase === "reading"
								? t("Reading {done} of {n}", { done: progress.done, n: progress.total })
								: t("Linking {done} of {n}", { done: progress.done, n: progress.total })}
						</span>
						{phase === "reading" && (
							<span className="font-mono text-[11px] text-muted-foreground">
								{remainingTime(seconds, t)}
							</span>
						)}
					</div>
					<Progress
						value={progress.total ? (progress.done / progress.total) * 100 : 0}
						className="h-1.5"
					/>
				</div>
			)}

			{(phase === "review" || (phase === "reading" && rows.length > 0)) && (
				<div className="flex flex-wrap items-center gap-2.5 text-[11px]">
					<span className="rounded bg-green-600/15 px-1.5 py-0.5">
						{t("Exact: {n}", { n: countOf("exact") })}
					</span>
					<span className="rounded bg-amber-500/15 px-1.5 py-0.5">
						{t("Probable: {n}", { n: countOf("probable") })}
					</span>
					<span className="rounded bg-muted px-1.5 py-0.5">
						{t("No match: {n}", {
							n: countOf("none") + rows.filter((f) => !f.result).length,
						})}
					</span>
					<ToggleGroup
						type="single"
						variant="outline"
						size="sm"
						className="ml-auto"
						value={filter}
						onValueChange={(v) => (v === "all" || v === "review") && setFilter(v)}
					>
						<ToggleGroupItem value="all" className="h-6 px-2 text-[11px]">
							{t("All")}
						</ToggleGroupItem>
						<ToggleGroupItem value="review" className="h-6 px-2 text-[11px]">
							{t("Unchecked")}
						</ToggleGroupItem>
					</ToggleGroup>
				</div>
			)}

			{phase !== "choose" && (
				<DialogBody className="min-h-48 flex-1" onViewportChange={setViewport}>
					<ScrollRootContext.Provider value={viewport}>
						<div className="flex flex-col divide-y">
							{visibleItems.map((f) => (
								<LinkRowItem
									key={f.card.front?.blob ?? f.card.id}
									row={f}
									locked={phase === "applying"}
									onEnlarge={enlarge}
									onChange={(c) => f.card.front && change(f.card.front.blob, c)}
								/>
							))}
						</div>
					</ScrollRootContext.Provider>
				</DialogBody>
			)}

			<DialogFooter className="items-center">
				{phase === "choose" && (
					<Button size="sm" onClick={begin} disabled={chosenCards.length === 0}>
						<Icon icon="lucide:scan-text" />
						{t("Start ({n})", { n: chosenCards.length })}
					</Button>
				)}
				{phase === "reading" && (
					<Button size="sm" variant="outline" onClick={cancelReading}>
						<Icon icon="lucide:x" />
						{t("Stop and review what was read")}
					</Button>
				)}
				{phase === "review" && (
					<Button size="sm" onClick={apply} disabled={toLink.length === 0}>
						<Icon icon="lucide:link-2" />
						{t("Link {n}", { n: toLink.length })}
					</Button>
				)}
				{phase === "applying" && (
					<Button size="sm" variant="outline" onClick={() => (stop.current = true)}>
						<Icon icon="lucide:x" />
						{t("Stop")}
					</Button>
				)}
			</DialogFooter>
			<EnlargeCards
				blob={enlarged?.blob ?? null}
				original={enlarged?.original ?? null}
				onClose={() => setEnlarged(null)}
			/>
		</AdaptiveDialog>
	);
}

function Choice({
	isActive: active,
	onClick,
	title,
	detail,
	disabled: isDisabled,
}: {
	isActive: boolean;
	onClick: () => void;
	title: string;
	detail: string;
	disabled?: boolean;
}) {
	return (
		<button
			type="button"
			onClick={onClick}
			disabled={isDisabled}
			aria-pressed={active}
			className={cn(
				"flex flex-col items-stretch gap-0.5 rounded-lg border p-2.5 text-left transition-colors hover:bg-accent disabled:pointer-events-none disabled:opacity-50",
				active && "border-primary bg-primary/10",
			)}
		>
			<span className="text-xs font-medium">{title}</span>
			<span className="text-[11px] text-muted-foreground">{detail}</span>
		</button>
	);
}

const LinkRowItem = memo(function LinkRowItem({
	row,
	locked: blocked,
	onEnlarge,
	onChange: onUpdate,
}: {
	row: LinkRow;
	locked: boolean;
	onEnlarge: (blob: string, original: CardSummary | null) => void;
	onChange: (c: Partial<LinkRow>) => void;
}) {
	const { t } = useLang();
	const settings = useDeck((s) => s.deck?.settings);
	const [el, setEl] = useState<HTMLDivElement | null>(null);
	const visible = useVisible(el);
	const { card, result: r } = row;
	const confidence = r?.confidence ?? "none";
	const chosen = r?.candidates.find((c) => c.id === row.chosen) ?? null;
	const options: SelectOption<string>[] = [
		{ value: NONE, label: t("Don't link") },
		...(r?.candidates ?? []).map((c) => ({
			value: c.id,
			label: `${c.printedName ?? c.name} · ${c.set.toUpperCase()} ${c.collectorNumber}${c.lang !== "en" ? ` · ${c.lang}` : ""}`,
		})),
	];
	const readText = [card.meta.name, ...(r?.lines ?? [])].filter(Boolean).join(" · ");
	const enlarge = () => card.front && onEnlarge(card.front.blob, chosen);
	const thumbnail =
		"h-14 w-10 shrink-0 cursor-zoom-in overflow-hidden rounded-[3px] bg-muted outline-none transition hover:ring-2 hover:ring-primary/60 focus-visible:ring-2 focus-visible:ring-ring";

	return (
		<div ref={setEl} className="flex items-center gap-2.5 py-1.5">
			<Checkbox
				checked={row.marked}
				disabled={blocked || !row.chosen}
				onCheckedChange={(v) => onUpdate({ marked: v === true })}
				aria-label={t("Link this one")}
			/>
			<button type="button" className={thumbnail} onClick={enlarge} aria-label={t("View large")}>
				{visible && card.front && settings && (
					<img
						src={thumbnailUrl(
							card.front.blob,
							encodeParams(settings, NEUTRAL_EDITS, false, 0),
							146,
						)}
						alt=""
						loading="lazy"
						className="size-full object-cover"
					/>
				)}
			</button>
			<div className="min-w-0 flex-1">
				<div className="truncate text-[11px] text-muted-foreground">{readText || "—"}</div>
				<div className="mt-1 flex items-center gap-1.5">
					<SelectField
						value={row.chosen ?? NONE}
						options={options}
						onChange={(v) =>
							onUpdate(v === NONE ? { chosen: null, marked: false } : { chosen: v, marked: true })
						}
						width="w-full max-w-md"
						ariaLabel={t("Scryfall card")}
					/>
					<span
						className={cn(
							"shrink-0 rounded-[3px] px-1.5 py-0.5 text-[10px] font-semibold",
							CONFIDENCE[confidence].className,
						)}
					>
						{t(CONFIDENCE[confidence].text)}
					</span>
				</div>
			</div>
			<button type="button" className={thumbnail} onClick={enlarge} aria-label={t("View large")}>
				{visible && chosen?.thumb && (
					<img
						src={searchUrl(chosen.thumb)}
						alt=""
						loading="lazy"
						className="size-full object-cover"
					/>
				)}
			</button>
		</div>
	);
});
