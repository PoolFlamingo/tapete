import type { CardPrice } from "@/bindings/CardPrice";
import type { PriceFrom } from "@/bindings/PriceFrom";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
import { cn } from "@/lib/utils";
import { type Currency, currencyFormat } from "./texts";

/** The price of one currency and where it is from. */
export function priceFrom(c: CardPrice, currency: Currency): PriceFrom | null {
	return currency === "eur" ? c.eurFrom : c.usdFrom;
}

/** A small mark with its explanation (a tooltip; with a finger, a tap). */
function Mark({ text, help, warn }: { text: string; help: string; warn?: boolean }) {
	return (
		<TapHelp help={help}>
			<span
				className={cn(
					"shrink-0 rounded px-1 text-[10px] leading-4",
					warn
						? "bg-amber-500/15 text-amber-700 dark:text-amber-400"
						: "bg-muted text-muted-foreground",
				)}
			>
				{text}
			</span>
		</TapHelp>
	);
}

/**
 * Where a card's price is from, next to its name: the printing (set code) and why that one, and
 * whether it is a foil-only or collector printing. Also what the printing of its custom image
 * costs, which is only shown (what counts is what it costs to play it). Comparing totals between
 * «cheapest», «chosen» and «most expensive» is only clear if each price says this.
 */
export function PriceOrigin({ card, currency }: { card: CardPrice; currency: Currency }) {
	const { t, lang } = useLang();
	const from = priceFrom(card, currency);
	const image = card.imagePrice;
	const imageValue = image ? (currency === "eur" ? image.eur : image.usd) : null;
	if (!from && imageValue == null) return null;
	return (
		<span className="flex min-w-0 flex-wrap items-center gap-1">
			{from && (
				<TapHelp help={t("The printing this price is from (set code).")}>
					<span className="shrink-0 font-mono text-[10px] text-muted-foreground uppercase">
						{from.set}
					</span>
				</TapHelp>
			)}
			{from?.why === "english" && (
				<Mark
					text={t("English printing")}
					help={t(
						"Scryfall gives no price to printings in other languages: this is the price of the same printing in English.",
					)}
				/>
			)}
			{from?.why === "chosenHasNone" && (
				<Mark
					warn
					text={t("Your printing has no price")}
					help={t(
						"Scryfall has no price for the printing in your deck, so it counts with its cheapest playable printing instead of as 0.",
					)}
				/>
			)}
			{from?.foil && (
				<Mark
					text={t("Foil only")}
					help={t("That printing only has a foil price, which is usually higher.")}
				/>
			)}
			{/* Only where the price is not already the lowest: the cheapest printing is sometimes a
			    borderless one, and its price is not inflated by its look. */}
			{from?.collector && from.why !== "cheapest" && from.why !== "chosenHasNone" && (
				<Mark
					warn
					text={t("Collector printing")}
					help={t(
						"Borderless, showcase, promo, special foil…: its price is for its look and scarcity, not for what the card does in a game.",
					)}
				/>
			)}
			{image && imageValue != null && (
				<Mark
					text={t("Your image: {set} {price}", {
						set: image.set.toUpperCase(),
						price: currencyFormat(lang, currency).format(imageValue),
					})}
					help={t(
						"The printing your custom image shows (read from its footer) costs this. It is the price of its look or collectability, so it is not in the total: what counts is what the card costs to play.",
					)}
				/>
			)}
		</span>
	);
}
