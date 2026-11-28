import { useLayoutEffect, useRef, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { MulliganMode } from "@/bindings/MulliganMode";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { cardsIn, useTable } from "@/stores/table-store";
import { perform, zoneOf } from "./actions";
import { CardImage, visibleFace } from "./card-image";
import { enlargeHandlers } from "./enlarge";
import { useMatch } from "./matches";
import { cardInRow } from "./mobile/hand-logic";
import { useMobileTable } from "./table-format";

/** How many go to the bottom on keeping (the same as the engine, `KeepHand`). */
export function bottomCount(mode: MulliganMode, mulligans: number, inHand: number): number | null {
	switch (mode) {
		case "londres":
			return Math.min(mulligans, inHand);
		case "londresPrimeroGratis":
			return Math.min(Math.max(0, mulligans - 1), inHand);
		case "amistoso":
			return 0;
		case "libre":
			return null;
	}
}

const RULES: Record<MulliganMode, string> = {
	londres: markForTranslation(
		"London: draw seven again and put one on the bottom for each mulligan.",
	),
	londresPrimeroGratis: markForTranslation(
		"London with the first one free: the first mulligan doesn't cost a card.",
	),
	amistoso: markForTranslation("Friendly: draw seven again and don't put any on the bottom."),
	libre: markForTranslation("Free: put as many as you want on the bottom."),
};

/**
 * **The opening hand** (`capturas/pablo/02.jpg`): the hand in large, "Keep" or
 * "Mulligan", with the chosen rule. On keeping, you choose the ones that go to
 * the bottom.
 */
export function Mulligan() {
	const { t } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const decided = useTable((s) => s.general?.mulligan?.decididos.includes(me) ?? true);
	const has = useTable((s) => s.general?.mulligan != null);
	const hand = useTable((s) => cardsIn(s, zoneOf(me, "mano")));
	const cards = useTable((s) => s.cartas);
	const mulligans = useTable((s) => s.jugadores[me]?.mulligans ?? 0);
	const mode = useTable((s) => s.opciones?.mulligan ?? "londres");
	const multiplayer = useTable((s) => s.asientos.length > 1);
	const first = useTable((s) =>
		s.general ? (s.jugadores[s.general.turno.primero]?.nombre ?? null) : null,
	);
	const firstColor = useTable((s) =>
		s.general ? s.jugadores[s.general.turno.primero]?.color : undefined,
	);
	const currentMatch = useMatch();
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	// A phone held sideways (~390 dp high): the cards in a single row that adjusts to
	// the room left by the title and the buttons, which are always visible.
	const inRow = mobile && horizontal;
	const row = useRef<HTMLDivElement>(null);
	const [gap, setSpace] = useState({ w: 0, h: 0 });
	const isOpen = has && !decided;
	useLayoutEffect(() => {
		const el = row.current;
		if (!inRow || !isOpen || !el) return;
		const measure = () => setSpace({ w: el.clientWidth, h: el.clientHeight });
		measure();
		const ro = new ResizeObserver(measure);
		ro.observe(el);
		return () => ro.disconnect();
	}, [inRow, isOpen]);
	const [bottom, setBottom] = useState<CardId[]>([]);
	if (!isOpen) return null;
	// How far the chosen one drops (`translate-y-2`) also has to fit.
	const card = cardInRow(gap.w, Math.max(0, gap.h - 10), hand.length);
	const isDue = bottomCount(mode, mulligans, hand.length);
	const ready = isDue === null || bottom.length === isDue;
	const toggle = (id: CardId) =>
		setBottom((f) => (f.includes(id) ? f.filter((x) => x !== id) : [...f, id]));
	return (
		<div
			className={cn(
				"absolute inset-0 z-[8500] flex flex-col items-center justify-center bg-black/70 backdrop-blur-sm",
				inRow ? "gap-1.5 px-2 py-1.5" : mobile ? "gap-2 p-2" : "gap-4 p-6",
			)}
		>
			<div className="shrink-0 text-center text-white">
				<h2 className={cn("font-semibold", inRow ? "text-sm" : "text-lg")}>
					{t("Your opening hand")}
				</h2>
				<p className={cn("text-xs text-white/70", inRow && "line-clamp-1")}>{t(RULES[mode])}</p>
				{multiplayer && first && (
					<p
						className={cn(
							"mx-auto mt-1 flex w-fit max-w-full items-center gap-1.5 rounded-2xl bg-primary px-3 font-semibold text-primary-foreground shadow-lg",
							inRow ? "py-0.5 text-xs" : "py-1 text-sm",
						)}
					>
						<span
							className="size-2.5 shrink-0 rounded-full ring-1 ring-white/70"
							style={{ background: firstColor }}
						/>
						<Icon icon="lucide:flag" className="size-3.5 shrink-0" />
						<span className={cn("min-w-0", inRow && "truncate")}>
							{currentMatch?.empieza?.porque === "perdio"
								? t("{quien} goes first, having lost the previous game", { quien: first })
								: currentMatch?.empieza?.porque === "elegido"
									? t("{quien} goes first", { quien: first })
									: t("Chosen at random: {quien} goes first", { quien: first })}
						</span>
					</p>
				)}
				{mulligans > 0 && (
					<p className="text-xs text-white/70">{t("Mulligans: {n}", { n: mulligans })}</p>
				)}
				{isDue !== null && isDue > 0 && (
					<p className="mt-1 text-xs text-amber-300">
						{t("Choose {n} cards to put on the bottom ({hechas} chosen).", {
							n: isDue,
							hechas: bottom.length,
						})}
					</p>
				)}
			</div>
			<div
				ref={row}
				className={cn(
					"flex max-w-full justify-center",
					inRow ? "min-h-0 w-full flex-1 flex-nowrap items-center gap-1.5" : "flex-wrap gap-2.5",
				)}
			>
				{hand.map((id) => {
					const c = cards[id];
					if (!c) return null;
					const chosen = bottom.includes(id);
					return (
						<button
							key={id}
							type="button"
							onClick={() => isDue !== 0 && toggle(id)}
							{...enlargeHandlers(id)}
							className={cn(
								"relative overflow-hidden rounded-carta shadow-xl transition",
								// On a phone sideways (411 dp high) the whole hand has to fit with its buttons.
								// Outside that, only the width (in rem, which scales with the interface size) and
								// the height by the card's ratio: a height in rem with a width in px distorted
								// the box when changing the scale and `object-cover` cut off the sides.
								inRow ? "shrink-0" : cn("aspect-[63/88]", mobile ? "w-26" : "w-43"),
								chosen && "opacity-50 ring-4 ring-amber-400",
								chosen && (inRow ? "translate-y-2" : "translate-y-3"),
							)}
							style={inRow ? { width: card.w, height: card.h } : undefined}
						>
							<CardImage imagen={visibleFace(c)} ancho={244} nombre={c.origen?.nombre} />
							{chosen && (
								<span className="absolute inset-x-0 bottom-2 text-center text-xs font-semibold text-amber-300">
									{t("To the bottom")}
								</span>
							)}
						</button>
					);
				})}
			</div>
			<div className="flex shrink-0 gap-2.5">
				<Button
					variant="outline"
					onClick={() => {
						setBottom([]);
						void perform({ que: "mulligan" });
					}}
				>
					<Icon icon="lucide:refresh-cw" className="size-4" />
					{t("Mulligan")}
				</Button>
				<Button
					disabled={!ready}
					onClick={() => {
						void perform({ que: "quedarseCon", alFondo: bottom }).then(() => setBottom([]));
					}}
				>
					<Icon icon="lucide:check" className="size-4" />
					{t("Keep")}
				</Button>
			</div>
		</div>
	);
}
