import type { DeckDetails } from "@/bindings/DeckDetails";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { Tag } from "@/bindings/Tag";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { COLORS } from "@/features/stats/texts";
import { localeOf, SCRYFALL_LANGUAGES } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { deckLanguages, WUBRG } from "./organize";

/** The tag colors (the same ones Rust accepts). */
export const TAG_COLORS: Record<string, { dot: string; chip: string; name: string }> = {
	gray: {
		dot: "bg-zinc-400",
		chip: "bg-zinc-500/15 text-zinc-700 ring-zinc-500/30 dark:text-zinc-300",
		name: markForTranslation("Grey"),
	},
	red: {
		dot: "bg-red-500",
		chip: "bg-red-500/15 text-red-700 ring-red-500/30 dark:text-red-300",
		name: markForTranslation("Red"),
	},
	orange: {
		dot: "bg-orange-500",
		chip: "bg-orange-500/15 text-orange-700 ring-orange-500/30 dark:text-orange-300",
		name: markForTranslation("Orange"),
	},
	amber: {
		dot: "bg-amber-400",
		chip: "bg-amber-400/20 text-amber-800 ring-amber-500/30 dark:text-amber-200",
		name: markForTranslation("Amber"),
	},
	green: {
		dot: "bg-green-500",
		chip: "bg-green-500/15 text-green-700 ring-green-500/30 dark:text-green-300",
		name: markForTranslation("Green"),
	},
	teal: {
		dot: "bg-teal-500",
		chip: "bg-teal-500/15 text-teal-700 ring-teal-500/30 dark:text-teal-300",
		name: markForTranslation("Teal"),
	},
	sky: {
		dot: "bg-sky-500",
		chip: "bg-sky-500/15 text-sky-700 ring-sky-500/30 dark:text-sky-300",
		name: markForTranslation("Sky"),
	},
	blue: {
		dot: "bg-blue-600",
		chip: "bg-blue-600/15 text-blue-700 ring-blue-600/30 dark:text-blue-300",
		name: markForTranslation("Blue"),
	},
	violet: {
		dot: "bg-violet-500",
		chip: "bg-violet-500/15 text-violet-700 ring-violet-500/30 dark:text-violet-300",
		name: markForTranslation("Violet"),
	},
	pink: {
		dot: "bg-pink-500",
		chip: "bg-pink-500/15 text-pink-700 ring-pink-500/30 dark:text-pink-300",
		name: markForTranslation("Pink"),
	},
};

export const TAG_COLOR_IDS = Object.keys(TAG_COLORS);

/**
 * A tag's color dot or, if it has an icon, its icon in that color (it is as wide as the row of
 * dots: nothing gets out of place).
 */
export function TagDot({
	color,
	icon,
	className,
}: {
	color: string;
	icon?: string | null;
	className?: string;
}) {
	if (icon)
		return (
			<Icon
				icon={icon}
				className={cn(
					"-mx-[3px] size-3.5 shrink-0",
					(TAG_COLORS[color] ?? TAG_COLORS.gray).chip
						.split(" ")
						.filter((c) => c.startsWith("text-") || c.startsWith("dark:text-")),
					className,
				)}
			/>
		);
	return (
		<span
			className={cn(
				"inline-block size-2 shrink-0 rounded-full",
				(TAG_COLORS[color] ?? TAG_COLORS.gray).dot,
				className,
			)}
		/>
	);
}

export function TagChip({ tag, className }: { tag: Tag; className?: string }) {
	return (
		<span
			className={cn(
				"inline-flex max-w-full items-center gap-1 truncate rounded-full px-1.5 py-px text-[10px] leading-4 font-medium ring-1 ring-inset",
				(TAG_COLORS[tag.color] ?? TAG_COLORS.gray).chip,
				className,
			)}
		>
			{tag.icon && <Icon icon={tag.icon} className="-ml-0.5 size-3 shrink-0" />}
			<span className="truncate">{tag.name}</span>
		</span>
	);
}

/** A deck's tags, up to `max` (and “+n”). */
export function TagChips({
	ids,
	tags,
	max = 3,
	className,
}: {
	ids: string[];
	tags: Tag[];
	max?: number;
	className?: string;
}) {
	const deckTags = tags.filter((t) => ids.includes(t.id));
	if (deckTags.length === 0) return null;
	const rest = deckTags.length - max;
	return (
		<div className={cn("flex min-w-0 flex-wrap gap-1", className)}>
			{deckTags.slice(0, max).map((t) => (
				<TagChip key={t.id} tag={t} />
			))}
			{rest > 0 && (
				<WithTooltip
					content={deckTags
						.slice(max)
						.map((t) => t.name)
						.join(", ")}
				>
					<span className="rounded-full px-1 text-[10px] leading-4 text-muted-foreground ring-1 ring-border ring-inset">
						+{rest}
					</span>
				</WithTooltip>
			)}
		</div>
	);
}

/** A mana circle with its letter (these are not the game symbols). */
export function Pip({ color, className }: { color: string; className?: string }) {
	const { t } = useLang();
	const c = COLORS[color];
	return (
		<WithTooltip content={t(c?.name ?? color)}>
			<span
				className={cn(
					"inline-flex size-4 shrink-0 items-center justify-center rounded-full font-mono text-[9px] leading-none font-bold shadow-sm ring-1 ring-black/15 dark:ring-white/30",
					c?.chip ?? "bg-muted",
					className,
				)}
			>
				{color}
			</span>
		</WithTooltip>
	);
}

/** A deck's color identity (colorless: “C”). */
export function ColorIdentityPips({ colors, className }: { colors: string[]; className?: string }) {
	const order = [...colors].sort(
		(a, b) =>
			WUBRG.indexOf(a as (typeof WUBRG)[number]) - WUBRG.indexOf(b as (typeof WUBRG)[number]),
	);
	return (
		<span className={cn("inline-flex items-center gap-0.5", className)}>
			{(order.length > 0 ? order : ["C"]).map((c) => (
				<Pip key={c} color={c} />
			))}
		</span>
	);
}

export const DECK_KINDS: Record<DeckKind, string> = {
	commander: markForTranslation("Commander"),
	constructed: markForTranslation("Constructed"),
	limited: markForTranslation("Limited"),
};

/**
 * Name of the cards' language: its own one (not translated), except Phyrexian, which is not in the
 * app's table.
 */
export const LANGUAGES: Record<string, string> = {
	...Object.fromEntries(SCRYFALL_LANGUAGES.map((i) => [i.code, i.native])),
	ph: markForTranslation("Phyrexian"),
};

/** A deck's languages by name; with a padlock if it was chosen by hand. */
export function LanguageNames({ deck, det }: { deck: DeckSummary; det?: DeckDetails }) {
	const { t } = useLang();
	const text = deckLanguages(deck, det)
		.map((l) => t(LANGUAGES[l] ?? l.toUpperCase()))
		.join(", ");
	return (
		<span className="inline-flex min-w-0 items-center justify-end gap-1">
			<span className="truncate">{text || "—"}</span>
			{deck.langOverride && (
				<WithTooltip content={t("Set by hand")}>
					<Icon icon="lucide:lock" className="size-3 shrink-0 text-muted-foreground" />
				</WithTooltip>
			)}
		</span>
	);
}

/** The formats that can be filtered (the statistics ones). */
export const FORMATS: Record<string, string> = {
	standard: "Standard",
	pioneer: "Pioneer",
	modern: "Modern",
	legacy: "Legacy",
	vintage: "Vintage",
	commander: "Commander",
	pauper: "Pauper",
	historic: "Historic",
	brawl: "Brawl",
};

/** A short date according to the interface language. */
export function useDateFormat() {
	const { lang } = useLang();
	return (ms: number | null, withTime = true) =>
		ms === null
			? "—"
			: new Date(ms).toLocaleString(localeOf(lang), {
					dateStyle: "medium",
					...(withTime ? { timeStyle: "short" as const } : {}),
				});
}

/** “3 days ago”, “2 h ago”… */
export function useTimeAgo() {
	const { lang } = useLang();
	const rtf = new Intl.RelativeTimeFormat(localeOf(lang), { numeric: "auto" });
	return (ms: number | null) => {
		if (ms === null) return "—";
		const s = (ms - Date.now()) / 1000;
		const a = Math.abs(s);
		if (a < 60) return rtf.format(Math.round(s), "second");
		if (a < 3600) return rtf.format(Math.round(s / 60), "minute");
		if (a < 86400) return rtf.format(Math.round(s / 3600), "hour");
		if (a < 86400 * 30) return rtf.format(Math.round(s / 86400), "day");
		if (a < 86400 * 365) return rtf.format(Math.round(s / (86400 * 30)), "month");
		return rtf.format(Math.round(s / (86400 * 365)), "year");
	};
}

/** “€1.234,56” / “$80.00”. */
export function useMoney() {
	const { lang } = useLang();
	return (v: number | null, currency: "EUR" | "USD" = "EUR") =>
		v === null
			? "—"
			: new Intl.NumberFormat(localeOf(lang), {
					style: "currency",
					currency: currency,
					maximumFractionDigits: v >= 100 ? 0 : 2,
				}).format(v);
}

const COLOR_NAMES: Record<string, string> = {
	"": markForTranslation("Colourless"),
	W: markForTranslation("White"),
	U: markForTranslation("Blue"),
	B: markForTranslation("Black"),
	R: markForTranslation("Red"),
	G: markForTranslation("Green"),
	WU: "Azorius",
	UB: "Dimir",
	BR: "Rakdos",
	RG: "Gruul",
	WG: "Selesnya",
	WB: "Orzhov",
	UR: "Izzet",
	BG: "Golgari",
	WR: "Boros",
	UG: "Simic",
	WUB: "Esper",
	UBR: "Grixis",
	BRG: "Jund",
	WRG: "Naya",
	WUG: "Bant",
	WBG: "Abzan",
	WUR: "Jeskai",
	UBG: "Sultai",
	WBR: "Mardu",
	URG: "Temur",
	WUBRG: markForTranslation("Five colours"),
};

/** The name of a color identity (“Azorius”, “Esper”…), not translated. */
export function colorsName(colors: string[]): string {
	const key = WUBRG.filter((c) => colors.includes(c)).join("");
	return COLOR_NAMES[key] ?? markForTranslation("Four colours");
}

/** The mark of an experimental deck, next to its name. */
export function ExperimentalMark() {
	const { t } = useLang();
	return (
		<WithTooltip content={t("Experimental deck")}>
			<Icon
				icon="game-icons:erlenmeyer"
				className="size-3 shrink-0 text-primary"
				aria-label={t("Experimental deck")}
			/>
		</WithTooltip>
	);
}
