import type { ReviewedDeck } from "@/bindings/ReviewedDeck";
import type { TransferChoice } from "@/bindings/TransferChoice";
import type { TransferResolution } from "@/bindings/TransferResolution";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { type Choice, formatBytes, optionsFor } from "./logic";

/**
 * **The deck offer**, to choose what is received of each one: with proxies, only the original cards
 * or no, and —if it is already here— what to do with the existing one. Used by “Receive” (what
 * another device sends) and by importing a `.pbdeck`. It only paints and reports what was chosen
 * (`logic.ts` decides).
 */
export function DeckOffer({
	offer,
	chosen,
	onChange: onUpdate,
}: {
	offer: ReviewedDeck[];
	chosen: Choice[];
	onChange: (i: number, e: Choice) => void;
}) {
	return (
		<ul className="flex flex-col gap-2.5 p-1">
			{offer.map((d, i) => (
				<li key={i}>
					<DeckTile
						deck={d}
						chosen={chosen[i] ?? { choice: "withProxies", resolution: null }}
						onChange={(e) => onUpdate(i, e)}
					/>
				</li>
			))}
		</ul>
	);
}

function DeckTile({
	deck,
	chosen,
	onChange: onUpdate,
}: {
	deck: ReviewedDeck;
	chosen: Choice;
	onChange: (e: Choice) => void;
}) {
	const { t, lang } = useLang();
	const mobile = useFormFactor().size === "movil";
	const d = deck.deck;
	const accepts = chosen.choice !== "no";
	const optionName = (o: TransferChoice) =>
		o === "withProxies"
			? d.proxies
				? t("With proxies ({peso})", {
						peso: `${d.optimized ? "≈ " : ""}${formatBytes(d.size, lang)}`,
					})
				: t("Receive it ({peso})", { peso: formatBytes(d.size, lang) })
			: o === "originalsOnly"
				? t("Original cards only ({peso})", { peso: formatBytes(d.originalsSize, lang) })
				: t("No");
	return (
		<div className={cn("rounded-xl border p-2.5", !accepts && "opacity-70")}>
			<div className="flex gap-2.5">
				{d.cover ? (
					<img
						src={`data:image/jpeg;base64,${d.cover}`}
						alt=""
						className="h-14 w-10 shrink-0 rounded-[4px] object-cover"
					/>
				) : (
					<div className="flex h-14 w-10 shrink-0 items-center justify-center rounded-[4px] bg-muted text-muted-foreground">
						<Icon icon="lucide:layers" className="size-4" />
					</div>
				)}
				<div className="min-w-0 flex-1">
					<div className="truncate text-sm font-medium">{d.name}</div>
					<div className="text-muted-foreground">
						{t("{n} cards", { n: d.cards })}
						{d.proxies ? ` · ${t("with proxies")}` : ""}
					</div>
				</div>
			</div>
			<ToggleGroup
				type="single"
				variant="outline"
				size="sm"
				value={chosen.choice}
				onValueChange={(v) => v && onUpdate({ ...chosen, choice: v as TransferChoice })}
				className={cn("mt-2 w-full", mobile ? "flex-col" : "flex-wrap")}
				aria-label={t("What to do with this deck")}
			>
				{optionsFor(deck).map((o) => (
					<ToggleGroupItem
						key={o}
						value={o}
						className={cn("h-auto min-h-7 justify-start px-2 py-1 text-xs", mobile && "w-full")}
					>
						{optionName(o)}
					</ToggleGroupItem>
				))}
			</ToggleGroup>
			{deck.conflict && accepts && (
				<ConflictChoice
					deck={deck}
					resolution={chosen.resolution}
					onChange={(r) => onUpdate({ ...chosen, resolution: r })}
					onCancel={() => onUpdate({ choice: "no", resolution: null })}
				/>
			)}
		</div>
	);
}

/** “You already have this deck”: which one is more recent and what to do with the one here. */
function ConflictChoice({
	deck,
	resolution,
	onChange: onUpdate,
	onCancel,
}: {
	deck: ReviewedDeck;
	resolution: TransferResolution | null;
	onChange: (r: TransferResolution) => void;
	/** “Cancel”: this deck is not received. */
	onCancel: () => void;
}) {
	const { t, lang } = useLang();
	const mobile = useFormFactor().size === "movil";
	const c = deck.conflict;
	if (!c) return null;
	const formatDate = (ms: number) =>
		new Intl.DateTimeFormat(lang, { dateStyle: "medium", timeStyle: "short" }).format(new Date(ms));
	const who =
		c.newer === "here"
			? t("The one here is more recent.")
			: c.newer === "incoming"
				? t("The incoming one is more recent.")
				: c.newer === "same"
					? t("It's the same version.")
					: "";
	return (
		<div className="mt-2 flex flex-col gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/10 p-2">
			<div className="flex items-start gap-1.5">
				<Icon icon="lucide:triangle-alert" className="mt-0.5 size-3.5 shrink-0 text-amber-500" />
				<div>
					<div className="font-medium">
						{t("You already have this deck: “{nombre}”.", { nombre: c.name })}
					</div>
					<div className="text-muted-foreground">
						{t("Last changed on {fecha}.", { fecha: formatDate(c.updatedAt) })} {who}
					</div>
				</div>
			</div>
			<ToggleGroup
				type="single"
				variant="outline"
				size="sm"
				value={resolution ?? ""}
				onValueChange={(v) => {
					if (v === "cancelar") onCancel();
					else if (v) onUpdate(v as TransferResolution);
				}}
				className={cn("w-full", mobile ? "flex-col" : "flex-wrap")}
				aria-label={t("What to do with the one here")}
			>
				<ToggleGroupItem
					value="replace"
					className={cn("h-auto min-h-7 justify-start px-2 py-1 text-xs", mobile && "w-full")}
				>
					{t("Replace the one here")}
				</ToggleGroupItem>
				<ToggleGroupItem
					value="keepBoth"
					className={cn("h-auto min-h-7 justify-start px-2 py-1 text-xs", mobile && "w-full")}
				>
					{t("Keep both")}
				</ToggleGroupItem>
				<ToggleGroupItem
					value="cancelar"
					className={cn("h-auto min-h-7 justify-start px-2 py-1 text-xs", mobile && "w-full")}
				>
					{t("Cancel")}
				</ToggleGroupItem>
			</ToggleGroup>
			{resolution === "replace" && (
				<p className="text-[11px] leading-snug text-muted-foreground">
					{t(
						"Your deck stays with its tags, favorite, notes, language and games; it takes the cards, the play lists and the cover from the incoming one.",
					)}
				</p>
			)}
			{resolution === "replace" && deck.deck.optimized && (
				<p className="text-[11px] leading-snug text-amber-500">
					{t(
						"This deck arrives compressed: if you replace yours, you may lose its original images. To keep them, choose “Keep both” or ask for it in “Original quality”.",
					)}
				</p>
			)}
			{!resolution && (
				<p className="text-[11px] leading-snug text-muted-foreground">
					{t("Choose an option, or “No” to skip it.")}
				</p>
			)}
		</div>
	);
}
