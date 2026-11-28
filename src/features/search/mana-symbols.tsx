import { Fragment } from "react";
import { Icon } from "@/components/icon";
import { splitSymbols } from "./query";

const COLOR: Record<string, string> = {
	W: "#f8f3d4",
	U: "#a9d1ec",
	B: "#b8aea8",
	R: "#ec9e7c",
	G: "#9ccb9f",
};
const NEUTRAL = "#cfc9c5";

/** A symbol's background: its color or, if it is hybrid (`W/U`), both half and half. */
function symbolBackground(symbol: string): string {
	const colors = symbol.split("/").flatMap((p) => (COLOR[p] ? [COLOR[p]] : []));
	if (colors.length === 2) return `linear-gradient(135deg, ${colors[0]} 50%, ${colors[1]} 50%)`;
	return colors[0] ?? NEUTRAL;
}

/** A Scryfall symbol without the braces (`T`, `2`, `W/U`…), sized to the text. */
export function ManaSymbol({ simbolo: symbol }: { simbolo: string }) {
	return (
		<span
			role="img"
			aria-label={`{${symbol}}`}
			className="mx-px inline-flex size-[1.25em] items-center justify-center rounded-full align-[-0.2em] text-[0.8em] font-bold text-black shadow-[0_0_0_0.5px_rgba(0,0,0,0.45)]"
			style={{ background: symbolBackground(symbol) }}
		>
			{symbol === "T" ? (
				<Icon icon="lucide:rotate-cw" className="size-[0.85em]" />
			) : symbol === "Q" ? (
				<Icon icon="lucide:rotate-ccw" className="size-[0.85em]" />
			) : symbol.includes("/") ? (
				""
			) : (
				symbol
			)}
		</span>
	);
}

/** A rules text or a cost, with its symbols painted. */
export function TextWithSymbols({ texto: text }: { texto: string }) {
	return (
		<>
			{splitSymbols(text).map((t, i) => (
				// The same text always splits the same way: its position is a stable key.
				<Fragment key={i}>{t.simbolo ? <ManaSymbol simbolo={t.texto} /> : t.texto}</Fragment>
			))}
		</>
	);
}
