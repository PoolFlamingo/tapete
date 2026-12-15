import type { BracketWhy } from "@/bindings/BracketWhy";
import type { CardPrice } from "@/bindings/CardPrice";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { LegalStatus } from "@/components/legal-status";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";

import { cn } from "@/lib/utils";

/** Why a card lets its deck be in that bracket and no lower. */
const WHY: Record<BracketWhy, { name: string; help: string }> = {
	nothing: {
		name: markForTranslation("Any bracket"),
		help: markForTranslation("Nothing in this card raises the deck's bracket by itself."),
	},
	extraTurn: {
		name: markForTranslation("Any bracket"),
		help: markForTranslation(
			"It gives extra turns: one such card fits in any bracket; two or more raise the deck to 4.",
		),
	},
	gameChanger: {
		name: markForTranslation("Bracket 3 or higher"),
		help: markForTranslation(
			"It's a Game Changer: up to three fit in bracket 3 and up to six in bracket 4; with more, the deck is bracket 5.",
		),
	},
	fastMana: {
		name: markForTranslation("Bracket 4 or higher"),
		help: markForTranslation(
			"It's a fast-mana Game Changer: none fit in bracket 3 and up to three in bracket 4; with more, the deck is bracket 5.",
		),
	},
	landDenial: {
		name: markForTranslation("Bracket 5"),
		help: markForTranslation("It's mass land denial, which only fits in bracket 5."),
	},
	notLegal: {
		name: markForTranslation("No bracket"),
		help: markForTranslation("It can't be played in Commander."),
	},
};

const COLOR: Record<BracketWhy, string> = {
	nothing: "text-muted-foreground",
	extraTurn: "border-sky-600/40 text-sky-700 dark:text-sky-400",
	gameChanger: "border-amber-600/50 text-amber-700 dark:text-amber-400",
	fastMana: "border-orange-600/50 text-orange-700 dark:text-orange-400",
	landDenial: "border-destructive/50 text-destructive",
	notLegal: "border-destructive/50 text-destructive",
};

/** Names of the formats (they are not translated), by Scryfall's key. */
const FORMAT_NAMES: Record<string, string> = {
	standard: "Standard",
	pioneer: "Pioneer",
	modern: "Modern",
	legacy: "Legacy",
	vintage: "Vintage",
	commander: "Commander",
	oathbreaker: "Oathbreaker",
	alchemy: "Alchemy",
	historic: "Historic",
	brawl: "Brawl",
	competitivebrawl: "Comp. Brawl",
	timeless: "Timeless",
	pauper: "Pauper",
	penny: "Penny",
};

/** To sort by bracket: what cannot be played first (it has to be taken out), then from 5 to 1. */
export function bracketRank(c: CardPrice): number {
	return c.bracket ? (c.bracket.level ?? 6) : 0;
}

/**
 * A card's lowest bracket («3+»; in a deck that is not Commander, only an icon), which opens why and
 * the formats where it is legal. Everything comes from Scryfall's data already saved: opening it
 * asks for nothing.
 */
export function CardBracketButton({ card }: { card: CardPrice }) {
	const { t } = useLang();
	const b = card.bracket;
	if (!b && card.legalities.length === 0) return null;
	const why = b && WHY[b.why];
	return (
		<Popover>
			<PopoverTrigger asChild>
				<Button
					size="xs"
					variant="outline"
					// With a finger the target is the whole row's height, though the label stays small.
					className={cn(
						"relative h-5 min-w-9 px-1.5 font-mono text-[11px] [[data-touch]_&]:after:absolute [[data-touch]_&]:after:-inset-x-1 [[data-touch]_&]:after:-inset-y-2.5",
						b && COLOR[b.why],
					)}
					aria-label={
						why
							? t("{card}: {bracket}. See its legal formats", {
									card: card.name,
									bracket: t(why.name),
								})
							: t("{card}: see its legal formats", { card: card.name })
					}
				>
					{!b ? (
						<Icon icon="lucide:scale" />
					) : b.level === null ? (
						<Icon icon="lucide:ban" />
					) : (
						`${b.level}${b.level < 5 ? "+" : ""}`
					)}
				</Button>
			</PopoverTrigger>
			<PopoverContent
				collisionPadding={8}
				className="flex w-80 max-w-[90vw] flex-col gap-2.5 p-2.5 text-xs"
			>
				<span className="font-semibold">{card.name}</span>
				{b && why && (
					<div className="flex flex-col gap-0.5">
						<span className={cn("font-medium", b.why !== "nothing" && COLOR[b.why])}>
							{t(why.name)}
						</span>
						<span className="text-[11px] text-muted-foreground">{t(why.help)}</span>
					</div>
				)}
				{card.legalities.length > 0 && (
					<div className="grid grid-cols-[repeat(2,minmax(0,1fr))] gap-1">
						{card.legalities.map((l) => (
							<div
								key={l.format}
								className="flex min-w-0 items-center justify-between gap-1.5 rounded-md border px-2 py-1"
							>
								<span className="truncate">{FORMAT_NAMES[l.format] ?? l.format}</span>
								<LegalStatus state={l.status} />
							</div>
						))}
					</div>
				)}
			</PopoverContent>
		</Popover>
	);
}
