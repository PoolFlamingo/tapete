import { cn } from "@/lib/utils";

/**
 * **Noto** emoji (SVG or, if they weighed a lot, PNG) instead of the system emoji font: that
 * way they look the same on Linux, Windows (Segoe UI Emoji has no flags) and macOS. Only
 * the ones the app uses are here: `scripts/emoji-noto.mjs` copies them to
 * `src/assets/emoji/`.
 */
const IMAGES = import.meta.glob<string>("@/assets/emoji/*.{svg,png}", {
	eager: true,
	query: "?url",
	import: "default",
});

const BY_NAME = new Map(
	Object.entries(IMAGES).map(([path, url]) => [
		path.slice(path.lastIndexOf("/") + 1).replace(/\.(svg|png)$/, ""),
		url,
	]),
);

/** The Noto code points (`emoji_u1f1ea_1f1f8`), without the variation selector. */
export function notoName(emoji: string): string {
	return `emoji_u${[...emoji]
		.map((c) => c.codePointAt(0) ?? 0)
		.filter((p) => p !== 0xfe0f)
		.map((p) => p.toString(16).padStart(4, "0"))
		.join("_")}`;
}

/** The URL of an emoji's image, if the app ships it. */
export function emojiUrl(emoji: string): string | undefined {
	return BY_NAME.get(notoName(emoji));
}

/** Two country letters (ISO 3166) → its flag, as text. */
export function flagOf(country: string): string {
	return [...country.toUpperCase()]
		.map((c) => String.fromCodePoint(0x1f1e6 + c.charCodeAt(0) - 65))
		.join("");
}

/** A text-sized emoji. If there is no image for it, the character as is. */
export function Emoji({
	children,
	alt,
	className,
}: {
	children: string;
	alt?: string;
	className?: string;
}) {
	const url = emojiUrl(children);
	if (!url) return <span className={className}>{children}</span>;
	return (
		<img
			src={url}
			alt={alt ?? children}
			draggable={false}
			className={cn("inline-block size-[1.15em] shrink-0 align-[-0.2em]", className)}
		/>
	);
}

/** A country's flag (`pais="ES"`). */
export function Flag({
	pais: country,
	alt,
	className,
}: {
	pais: string;
	alt?: string;
	className?: string;
}) {
	return (
		<Emoji alt={alt ?? country} className={className}>
			{flagOf(country)}
		</Emoji>
	);
}
