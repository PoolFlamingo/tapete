/**
 * The “Identify by photo” tray: one row per photo (or per card the scanner recognizes) with the
 * straightened photo, the proposed printing next to it to compare them, how it was found out, a
 * selector to correct it and, in deck mode, the copies. Shared by the dialog and the live scanner.
 */
import type { CardSummary } from "@/bindings/CardSummary";
import { NumberField, SelectField, type SelectOption } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { searchUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { useRecognize } from "@/stores/recognize-store";
import { useSearch } from "@/stores/search-store";
import { chosenCard, itemOptions, type RecognizedItem } from "./logic";

/** How many printings are offered in the selector (the most similar ones first). */
const MAX_OPTIONS = 40;

function cardLabel(c: CardSummary): string {
	const language = c.lang && c.lang !== "en" ? ` · ${c.lang.toUpperCase()}` : "";
	return `${c.printedName ?? c.name} · ${c.set.toUpperCase()} ${c.collectorNumber}${language}`;
}

export function Tray({ items, compact = false }: { items: RecognizedItem[]; compact?: boolean }) {
	return (
		<ul className="flex flex-col gap-1.5 p-1">
			{items.map((i) => (
				<GameRow key={i.key} item={i} compact={compact} />
			))}
		</ul>
	);
}

function GameRow({ item, compact }: { item: RecognizedItem; compact: boolean }) {
	const { t, message } = useLang();
	const mode = useRecognize((s) => s.mode);
	const r = item.recognized;
	const chosen = chosenCard(item);
	const remove = () => useRecognize.getState().remove(item.key);

	const winMethod = (() => {
		if (!r) return "";
		if (!chosen) return t("Not recognised: choose the card.");
		if (r.confidence === "probable") return t("Check it: the name wasn't read completely.");
		switch (r.matchedBy) {
			case "footer":
				return t("Exact: from the set and number in the footer.");
			case "artwork":
				return t("From the illustration: check the printing.");
			default:
				return t("From the name only: choose the printing.");
		}
	})();
	const notice = !chosen || r?.confidence === "probable";

	const all = itemOptions(item);
	const printingCount = r?.printings.length ?? 0;
	const ops: SelectOption<string>[] = all
		.filter((_, i) => i < MAX_OPTIONS || all[i].id === item.chosen)
		.map((c) => ({
			value: c.id,
			label: cardLabel(c),
			group: all.indexOf(c) < printingCount ? t("Printings") : t("Other cards"),
		}));

	return (
		<li className="flex items-start gap-2.5 rounded-lg border bg-card p-2">
			<div className="flex shrink-0 gap-1">
				{r?.thumbnail ? (
					<img src={r.thumbnail} alt={t("Photo")} className="w-12 rounded-sm object-contain" />
				) : (
					<div className="flex aspect-[63/88] w-12 items-center justify-center rounded-sm bg-muted">
						{item.state === "reading" ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icon icon="lucide:image-off" className="size-4 text-muted-foreground" />
						)}
					</div>
				)}
				{chosen?.thumb && !compact && (
					<img
						src={searchUrl(chosen.thumb)}
						alt={chosen.name}
						className="w-12 rounded-sm object-contain"
					/>
				)}
			</div>
			<div className="flex min-w-0 flex-1 flex-col gap-1">
				{item.state === "reading" ? (
					<p className="truncate text-xs text-muted-foreground">
						{item.name ? `${item.name} · ` : ""}
						{t("Reading the card…")}
					</p>
				) : item.state === "failed" ? (
					<p className="text-xs text-destructive">
						{item.name ? `${item.name}: ` : ""}
						{message(item.error)}
					</p>
				) : (
					<>
						<p className="truncate text-xs font-medium">
							{chosen ? (chosen.printedName ?? chosen.name) : t("Not recognised")}
						</p>
						<p
							className={cn(
								"text-[11px]",
								notice ? "text-amber-600 dark:text-amber-400" : "text-muted-foreground",
							)}
						>
							{winMethod}
						</p>
						{ops.length > 0 && (
							<SelectField
								value={item.chosen ?? ""}
								options={ops}
								onChange={(id) => useRecognize.getState().choose(item.key, id)}
								width="w-full max-w-80"
								ariaLabel={t("Card")}
							/>
						)}
					</>
				)}
			</div>
			<div className="flex shrink-0 flex-col items-end gap-1">
				<WithTooltip content={t("Remove")}>
					<Button size="icon-sm" variant="ghost" aria-label={t("Remove")} onClick={remove}>
						<Icon icon="lucide:x" />
					</Button>
				</WithTooltip>
				{item.state === "ready" && chosen && mode.kind === "deck" && (
					<NumberField
						value={item.amount}
						onChange={(v) => useRecognize.getState().amount(item.key, v ?? 1)}
						min={1}
						max={99}
						step={1}
						width="w-14"
						ariaLabel={t("Copies")}
					/>
				)}
				{item.state === "ready" && chosen && mode.kind === "search" && (
					<WithTooltip content={t("View card details")}>
						<Button
							size="icon-sm"
							variant="outline"
							aria-label={t("View card details")}
							onClick={() => useSearch.getState().openDetails(chosen.id)}
						>
							<Icon icon="lucide:info" />
						</Button>
					</WithTooltip>
				)}
			</div>
		</li>
	);
}
