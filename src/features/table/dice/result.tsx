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
export function useStyleFor(actor: number | null): {
	style: DiceStyle;
	background: string | null;
} {
	const { color, mia: mine } = useRoller(actor);
	const view = useDiceAppearance((s) => s.view);
	useEffect(() => {
		void useDiceAppearance.getState().load();
	}, []);
	const style = useMemo(() => styleFor(view, color, mine), [view, color, mine]);
	const key = styleKey(style);
	const [background, setBackground] = useState<{ key: string; url: string } | null>(null);
	useEffect(() => {
		let alive = true;
		void backgroundCanvas(style).then((l) => {
			if (alive) setBackground({ key: key, url: backgroundUrl(l) });
		});
		return () => {
			alive = false;
		};
	}, [style, key]);
	return { style: style, background: background?.key === key ? background.url : null };
}

/** The dice of a roll of `faces` (the d100, its two d10; a die without a model, the d6 with its number). */
function diceFor(faces: number, value: number): RollPiece[] {
	const hasModel = [4, 6, 8, 10, 12, 20, 100].includes(faces);
	return diceForRoll(faces, value).map((d) => ({
		shape: "die" as const,
		...d,
		value: hasModel ? d.value : value,
	}));
}

function Pieces({
	pieces,
	style,
	background,
}: {
	pieces: RollPiece[];
	style: DiceStyle;
	background: string;
}) {
	return (
		<div className="flex flex-wrap items-center justify-center gap-2">
			{pieces.map((p, i) => (
				<StillPiece key={i} p={p} style={style} background={background} />
			))}
		</div>
	);
}

export function RandomResult({
	change,
	actor,
}: {
	change: RandomChange | null;
	/** Who rolled (their dice); `null`, the table. */
	actor: number | null;
}) {
	const { t } = useLang();
	const { style, background } = useStyleFor(actor);
	if (!change) return null;
	// While the faces' background is painted (an instant), the gap.
	if (!background) return <div className="h-16" />;
	if (change.type === "dice") {
		const sum = change.rolls.reduce((a, x) => a + x.value, 0);
		const pieces = change.rolls.flatMap((x) => diceFor(x.faces, x.value));
		const d100 = change.rolls.some((x) => x.faces === 100);
		return (
			<div className="flex flex-col items-center gap-1.5 rounded-lg bg-muted/50 p-2.5">
				<Pieces pieces={pieces.slice(0, MAX_PIECES)} style={style} background={background} />
				{/* The ones that do not fit as pieces, as numbers. */}
				{pieces.length > MAX_PIECES && (
					<span className="text-center text-xs text-muted-foreground">
						{change.rolls.map((x) => x.value).join(" · ")}
					</span>
				)}
				{(change.rolls.length > 1 || d100) && (
					<span className="text-xs text-muted-foreground">{t("Sum: {n}", { n: sum })}</span>
				)}
			</div>
		);
	}
	if (change.type === "coins") {
		// With "until you lose", one row per batch.
		const tally = coinTally(change.coinFlips);
		return (
			<div className="flex flex-col items-center gap-1.5 rounded-lg bg-muted/50 p-2.5">
				{change.coinFlips.map((l, i) => (
					<Pieces
						key={i}
						pieces={l.slice(0, MAX_PIECES).map((face) => ({ shape: "coin" as const, face }))}
						style={style}
						background={background}
					/>
				))}
				{change.coinFlips.length > 1 && (
					<span className="text-xs text-muted-foreground">
						{t("Won: {won} · Lost: {lost}", tally)}
					</span>
				)}
			</div>
		);
	}
	return (
		<div className="flex items-center justify-center gap-2.5 rounded-lg bg-muted/50 p-2.5">
			<StillPiece
				p={{ shape: "planar", face: change.face }}
				style={style}
				background={background}
			/>
			<div className="flex flex-col text-sm font-semibold">
				{change.face === "planeswalk"
					? t("Planeswalk")
					: change.face === "chaos"
						? t("Chaos")
						: t("Blank")}
				<span className="text-xs font-normal text-muted-foreground">
					{t("This roll cost {n}", { n: change.cost })}
				</span>
			</div>
		</div>
	);
}

/**
 * How many flips were won and lost (Yusri, Fortune's Flame: one card per win, 2
 * damage per loss). Each flip is a list of coins flipped at once: with Krark's
 * Thumbs it is won if any comes up heads.
 */
export function coinTally(coinFlips: boolean[][]): { won: number; lost: number } {
	const won = coinFlips.filter((l) => l.some((x) => x)).length;
	return { won: won, lost: coinFlips.length - won };
}
