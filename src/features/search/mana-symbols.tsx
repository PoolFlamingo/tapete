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

/** El fondo de un símbolo: su color o, si es híbrido (`W/U`), los dos a medias. */
function symbolBackground(symbol: string): string {
	const colors = symbol.split("/").flatMap((p) => (COLOR[p] ? [COLOR[p]] : []));
	if (colors.length === 2) return `linear-gradient(135deg, ${colors[0]} 50%, ${colors[1]} 50%)`;
	return colors[0] ?? NEUTRAL;
}

/** Un símbolo de Scryfall sin las llaves (`T`, `2`, `W/U`…), a la medida del texto. */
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

/** Un texto de reglas o un coste, con sus símbolos pintados. */
export function TextWithSymbols({ texto: text }: { texto: string }) {
	return (
		<>
			{splitSymbols(text).map((t, i) => (
				// El mismo texto parte siempre igual: su posición es una clave estable.
				<Fragment key={i}>{t.simbolo ? <ManaSymbol simbolo={t.texto} /> : t.texto}</Fragment>
			))}
		</>
	);
}
