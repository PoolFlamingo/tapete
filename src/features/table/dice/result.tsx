import { useEffect, useMemo, useState } from "react";
import { useLang } from "@/components/language-provider";
import { type DiceStyle, styleFor, styleKey, useDiceAppearance, useRoller } from "./appearance";
import { StillPiece } from "./flat";
import { diceForRoll } from "./geometry";
import { MAX_PIECES, type RandomChange, type RollPiece } from "./queue";
import { backgroundCanvas, backgroundUrl } from "./textures";

/**
 * **The result of a roll**, with the same pieces that are rolled on the table
 * (the dice and the coin in 2D, with the color, finish, image and metal of
 * whoever rolled): in the banner that remains after the roll (`layer.tsx`) and
 * in the "Dice and coins" dialog. The result is the engine's; here it is only
 * painted.
 */

/** The style of `actor`'s pieces and their faces' background (`null` while it is painted). */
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

/** The dice of a roll of `faces` (the d100, its two d10; a die without a model, the d6 with its number). */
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
	/** Who rolled (their dice); `null`, the table. */
	actor: number | null;
}) {
	const { t } = useLang();
	const { estilo: style, fondo: background } = useStyleFor(actor);
	if (!change) return null;
	// While the faces' background is painted (an instant), the gap.
	if (!background) return <div className="h-16" />;
	if (change.tipo === "dados") {
		const sum = change.tiradas.reduce((a, x) => a + x.valor, 0);
		const pieces = change.tiradas.flatMap((x) => diceFor(x.caras, x.valor));
		const d100 = change.tiradas.some((x) => x.caras === 100);
		return (
			<div className="flex flex-col items-center gap-1.5 rounded-lg bg-muted/50 p-2.5">
				<Pieces piezas={pieces.slice(0, MAX_PIECES)} estilo={style} fondo={background} />
				{/* The ones that do not fit as pieces, as numbers. */}
				{pieces.length > MAX_PIECES && (
					<span className="text-center text-xs text-muted-foreground">
						{change.tiradas.map((x) => x.valor).join(" · ")}
					</span>
				)}
				{(change.tiradas.length > 1 || d100) && (
					<span className="text-xs text-muted-foreground">{t("Sum: {n}", { n: sum })}</span>
				)}
			</div>
		);
	}
	if (change.tipo === "monedas") {
		// With "until you lose", one row per batch.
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
						? t("Chaos")
						: t("Blank")}
				<span className="text-xs font-normal text-muted-foreground">
					{t("This roll cost {n}", { n: change.coste })}
				</span>
			</div>
		</div>
	);
}
