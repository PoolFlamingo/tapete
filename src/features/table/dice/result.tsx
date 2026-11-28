import { useEffect, useMemo, useState } from "react";
import { useLang } from "@/components/language-provider";
import { type DiceStyle, styleFor, styleKey, useDiceAppearance, useRoller } from "./appearance";
import { StillPiece } from "./flat";
import { diceForRoll } from "./geometry";
import { MAX_PIECES, type RandomChange, type RollPiece } from "./queue";
import { backgroundCanvas, backgroundUrl } from "./textures";

/**
 * **El resultado de una tirada**, con las mismas piezas que se tiran en la
 * mesa (los dados y la moneda en 2D, con el color, el acabado, la imagen y
 * el metal de quien tiró): en el cartel que queda tras la tirada
 * (`capa.tsx`) y en el diálogo «Dados y monedas». El resultado es el del
 * motor; aquí solo se pinta.
 */

/** El estilo de las piezas de `actor` y el fondo de sus caras (`null` mientras se pinta). */
export function useStyleFor(actor: number | null): { estilo: DiceStyle; fondo: string | null } {
	const { color, mia: mine } = useRoller(actor);
	const view = useDiceAppearance((s) => s.vista);
	useEffect(() => {
		void useDiceAppearance.getState().cargar();
	}, []);
	const style = useMemo(() => styleFor(view, color, mine), [view, color, mine]);
	const key = styleKey(style);
	const [background, setBackground] = useState<{ clave: string; url: string } | null>(null);
	useEffect(() => {
		let alive = true;
		void backgroundCanvas(style).then((l) => {
			if (alive) setBackground({ clave: key, url: backgroundUrl(l) });
		});
		return () => {
			alive = false;
		};
	}, [style, key]);
	return { estilo: style, fondo: background?.clave === key ? background.url : null };
}

/** Los dados de una tirada de `caras` (el d100, sus dos d10; un dado sin modelo, el d6 con su número). */
function diceFor(faces: number, value: number): RollPiece[] {
	const hasModel = [4, 6, 8, 10, 12, 20, 100].includes(faces);
	return diceForRoll(faces, value).map((d) => ({
		forma: "dado" as const,
		...d,
		valor: hasModel ? d.valor : value,
	}));
}

function Pieces({
	piezas: pieces,
	estilo: style,
	fondo: background,
}: {
	piezas: RollPiece[];
	estilo: DiceStyle;
	fondo: string;
}) {
	return (
		<div className="flex flex-wrap items-center justify-center gap-2">
			{pieces.map((p, i) => (
				<StillPiece key={i} p={p} estilo={style} fondo={background} />
			))}
		</div>
	);
}

export function RandomResult({
	cambio: change,
	actor,
}: {
	cambio: RandomChange | null;
	/** Quién tiró (sus dados); `null`, la mesa. */
	actor: number | null;
}) {
	const { t } = useLang();
	const { estilo: style, fondo: background } = useStyleFor(actor);
	if (!change) return null;
	// Mientras se pinta el fondo de las caras (un instante), el hueco.
	if (!background) return <div className="h-16" />;
	if (change.tipo === "dados") {
		const sum = change.tiradas.reduce((a, x) => a + x.valor, 0);
		const pieces = change.tiradas.flatMap((x) => diceFor(x.caras, x.valor));
		const d100 = change.tiradas.some((x) => x.caras === 100);
		return (
			<div className="flex flex-col items-center gap-1.5 rounded-lg bg-muted/50 p-2.5">
				<Pieces piezas={pieces.slice(0, MAX_PIECES)} estilo={style} fondo={background} />
				{/* Las que no caben como pieza, en números. */}
				{pieces.length > MAX_PIECES && (
					<span className="text-center text-xs text-muted-foreground">
						{change.tiradas.map((x) => x.valor).join(" · ")}
					</span>
				)}
				{(change.tiradas.length > 1 || d100) && (
					<span className="text-xs text-muted-foreground">{t("Suma: {n}", { n: sum })}</span>
				)}
			</div>
		);
	}
	if (change.tipo === "monedas") {
		// Con «hasta perder», una fila por tanda.
		return (
			<div className="flex flex-col items-center gap-1.5 rounded-lg bg-muted/50 p-2.5">
				{change.lanzamientos.map((l, i) => (
					<Pieces
						key={i}
						piezas={l
							.slice(0, MAX_PIECES)
							.map((face) => ({ forma: "moneda" as const, cara: face }))}
						estilo={style}
						fondo={background}
					/>
				))}
			</div>
		);
	}
	return (
		<div className="flex items-center justify-center gap-2.5 rounded-lg bg-muted/50 p-2.5">
			<StillPiece p={{ forma: "planar", cara: change.cara }} estilo={style} fondo={background} />
			<div className="flex flex-col text-sm font-semibold">
				{change.cara === "planeswalk"
					? t("Planeswalk")
					: change.cara === "caos"
						? t("Caos")
						: t("Nada")}
				<span className="text-xs font-normal text-muted-foreground">
					{t("Esta tirada costaba {n}", { n: change.coste })}
				</span>
			</div>
		</div>
	);
}
