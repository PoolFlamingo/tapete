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

/** Los colores de etiqueta (los mismos que acepta Rust). */
export const TAG_COLORS: Record<string, { punto: string; chip: string; nombre: string }> = {
	gray: {
		punto: "bg-zinc-400",
		chip: "bg-zinc-500/15 text-zinc-700 ring-zinc-500/30 dark:text-zinc-300",
		nombre: markForTranslation("Gris"),
	},
	red: {
		punto: "bg-red-500",
		chip: "bg-red-500/15 text-red-700 ring-red-500/30 dark:text-red-300",
		nombre: markForTranslation("Rojo"),
	},
	orange: {
		punto: "bg-orange-500",
		chip: "bg-orange-500/15 text-orange-700 ring-orange-500/30 dark:text-orange-300",
		nombre: markForTranslation("Naranja"),
	},
	amber: {
		punto: "bg-amber-400",
		chip: "bg-amber-400/20 text-amber-800 ring-amber-500/30 dark:text-amber-200",
		nombre: markForTranslation("Ámbar"),
	},
	green: {
		punto: "bg-green-500",
		chip: "bg-green-500/15 text-green-700 ring-green-500/30 dark:text-green-300",
		nombre: markForTranslation("Verde"),
	},
	teal: {
		punto: "bg-teal-500",
		chip: "bg-teal-500/15 text-teal-700 ring-teal-500/30 dark:text-teal-300",
		nombre: markForTranslation("Turquesa"),
	},
	sky: {
		punto: "bg-sky-500",
		chip: "bg-sky-500/15 text-sky-700 ring-sky-500/30 dark:text-sky-300",
		nombre: markForTranslation("Celeste"),
	},
	blue: {
		punto: "bg-blue-600",
		chip: "bg-blue-600/15 text-blue-700 ring-blue-600/30 dark:text-blue-300",
		nombre: markForTranslation("Azul"),
	},
	violet: {
		punto: "bg-violet-500",
		chip: "bg-violet-500/15 text-violet-700 ring-violet-500/30 dark:text-violet-300",
		nombre: markForTranslation("Violeta"),
	},
	pink: {
		punto: "bg-pink-500",
		chip: "bg-pink-500/15 text-pink-700 ring-pink-500/30 dark:text-pink-300",
		nombre: markForTranslation("Rosa"),
	},
};

export const TAG_COLOR_IDS = Object.keys(TAG_COLORS);

/**
 * El punto de color de una etiqueta o, si tiene icono, su icono en ese color
 * (mide lo mismo de ancho que la fila de puntos: nada se descoloca).
 */
export function TagDot({
	color,
	icono: icon,
	className,
}: {
	color: string;
	icono?: string | null;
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
				(TAG_COLORS[color] ?? TAG_COLORS.gray).punto,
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

/** Las etiquetas de un deck, hasta `max` (y «+n»). */
export function TagChips({
	ids,
	etiquetas: tags,
	max = 3,
	className,
}: {
	ids: string[];
	etiquetas: Tag[];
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

/** Un círculo de maná con su letra (no son los símbolos del juego). */
export function Pip({ color, className }: { color: string; className?: string }) {
	const { t } = useLang();
	const c = COLORS[color];
	return (
		<WithTooltip content={t(c?.nombre ?? color)}>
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

/** La identidad de color de un deck (incolora: «C»). */
export function ColorIdentityPips({
	colores: colors,
	className,
}: {
	colores: string[];
	className?: string;
}) {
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
	constructed: markForTranslation("Construido"),
	limited: markForTranslation("Limitado"),
};

/**
 * Nombre del idioma de las cartas: el suyo propio (no se traduce), salvo el
 * phyrexiano, que no es de la tabla de la app.
 */
export const LANGUAGES: Record<string, string> = {
	...Object.fromEntries(SCRYFALL_LANGUAGES.map((i) => [i.codigo, i.nativo])),
	ph: markForTranslation("Phyrexiano"),
};

/** Los idiomas de un deck por su nombre; con un candado si se eligió a mano. */
export function LanguageNames({ deck, det }: { deck: DeckSummary; det?: DeckDetails }) {
	const { t } = useLang();
	const text = deckLanguages(deck, det)
		.map((l) => t(LANGUAGES[l] ?? l.toUpperCase()))
		.join(", ");
	return (
		<span className="inline-flex min-w-0 items-center justify-end gap-1">
			<span className="truncate">{text || "—"}</span>
			{deck.langOverride && (
				<WithTooltip content={t("Elegido a mano")}>
					<Icon icon="lucide:lock" className="size-3 shrink-0 text-muted-foreground" />
				</WithTooltip>
			)}
		</span>
	);
}

/** Los formatos que se pueden filtrar (los de las estadísticas). */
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

/** Una fecha corta según el idioma de la interfaz. */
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

/** «hace 3 días», «hace 2 h»… */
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

/** «€1.234,56» / «$80.00». */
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
	"": markForTranslation("Incoloro"),
	W: markForTranslation("Blanco"),
	U: markForTranslation("Azul"),
	B: markForTranslation("Negro"),
	R: markForTranslation("Rojo"),
	G: markForTranslation("Verde"),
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
	WUBRG: markForTranslation("Cinco colores"),
};

/** El nombre de una identidad de color («Azorius», «Esper»…), sin traducir. */
export function colorsName(colors: string[]): string {
	const key = WUBRG.filter((c) => colors.includes(c)).join("");
	return COLOR_NAMES[key] ?? markForTranslation("Cuatro colores");
}
