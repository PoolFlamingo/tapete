import { useLayoutEffect, useRef, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { MulliganMode } from "@/bindings/MulliganMode";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { cardsIn, useTable } from "@/stores/table-store";
import { perform, zoneOf } from "./actions";
import { FLIP_MS } from "./card-fx";
import { CardImage, visibleFace } from "./card-image";
import { PastSide, turnOver, whenImageReady } from "./card-plane";
import { enlargeHandlers } from "./enlarge";
import { useNoAnimations } from "./fps";
import { useMatch } from "./matches";
import { cardInRow } from "./mobile/hand-logic";
import { useMobileTable } from "./table-format";

/** How many go to the bottom on keeping (the same as the engine, `KeepHand`). */
export function bottomCount(mode: MulliganMode, mulligans: number, inHand: number): number | null {
	switch (mode) {
		case "london":
			return Math.min(mulligans, inHand);
		case "londonFirstFree":
			return Math.min(Math.max(0, mulligans - 1), inHand);
		case "friendly":
			return 0;
		case "free":
			return null;
	}
}

const RULES: Record<MulliganMode, string> = {
	london: markForTranslation(
		"London: draw seven again and put one on the bottom for each mulligan.",
	),
	londonFirstFree: markForTranslation(
		"London with the first one free: the first mulligan doesn't cost a card.",
	),
	friendly: markForTranslation("Friendly: draw seven again and don't put any on the bottom."),
	free: markForTranslation("Free: put as many as you want on the bottom."),
};

/** Between two cards of the opening hand. */
const DEAL_STEP_MS = 70;
/** Coming up onto the table, before turning over. */
const DEAL_MS = 180;

/**
 * A card of the opening hand, dealt: it comes in face down, one after another, and turns over. The
 * buttons are there from the first moment: whoever is in a hurry does not wait.
 */
function DealtCard({ c, order }: { c: CardView; order: number }) {
	const calm = useNoAnimations();
	const plane = useRef<HTMLDivElement>(null);
	const past = useRef<HTMLDivElement>(null);
	const shade = useRef<HTMLDivElement>(null);
	useLayoutEffect(() => {
		const el = plane.current;
		if (calm || !el) return;
		const delay = order * DEAL_STEP_MS;
		const on: Animation[] = [
			el.animate(
				[
					{ opacity: 0, translate: "0 28px" },
					{ opacity: 1, translate: "0 0" },
				],
				{ duration: DEAL_MS, delay, easing: "cubic-bezier(.2,.8,.2,1)", fill: "backwards" },
			),
		];
		const giveUp = whenImageReady(el, () => {
			on.push(
				...turnOver(
					el,
					{ past: past.current, shade: shade.current },
					{ duration: FLIP_MS, delay: delay + DEAL_MS },
				),
			);
		});
		return () => {
			giveUp();
			for (const a of on) a.cancel();
		};
	}, [calm, order]);
	return (
		<div ref={plane} className="relative size-full rounded-card shadow-xl">
			<CardImage image={visibleFace(c)} width={244} name={c.origin?.name} />
			{!calm && <PastSide image={c.back} width={244} past={past} shade={shade} />}
		</div>
	);
}

/**
 * **The opening hand** (`capturas/pablo/02.jpg`): the hand in large, "Keep" or
 * "Mulligan", with the chosen rule. On keeping, you choose the ones that go to
 * the bottom.
 */
export function Mulligan() {
	const { t } = useLang();
	const me = useTable((s) => s.me ?? 0);
	const decided = useTable((s) => s.general?.mulligan?.decided.includes(me) ?? true);
	const has = useTable((s) => s.general?.mulligan != null);
	const hand = useTable((s) => cardsIn(s, zoneOf(me, "hand")));
	const cards = useTable((s) => s.cards);
	const mulligans = useTable((s) => s.players[me]?.mulligans ?? 0);
	const mode = useTable((s) => s.options?.mulligan ?? "london");
	const multiplayer = useTable((s) => s.seats.length > 1);
	const first = useTable((s) =>
		s.general ? (s.players[s.general.turn.first]?.name ?? null) : null,
	);
	const firstColor = useTable((s) =>
		s.general ? s.players[s.general.turn.first]?.color : undefined,
	);
	const currentMatch = useMatch();
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	// A phone held sideways (~390 dp high): the cards in a single row that adjusts to
	// the room left by the title and the buttons, which are always visible.
	const inRow = mobile && horizontal;
	const row = useRef<HTMLDivElement>(null);
	const [space, setSpace] = useState({ w: 0, h: 0 });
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
	const card = cardInRow(space.w, Math.max(0, space.h - 10), hand.length);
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
							{currentMatch?.starter?.reason === "lost"
								? t("{who} goes first, having lost the previous game", { who: first })
								: currentMatch?.starter?.reason === "chosen"
									? t("{who} goes first", { who: first })
									: t("Chosen at random: {who} goes first", { who: first })}
						</span>
					</p>
				)}
				{mulligans > 0 && (
					<p className="text-xs text-white/70">{t("Mulligans: {n}", { n: mulligans })}</p>
				)}
				{isDue !== null && isDue > 0 && (
					<p className="mt-1 text-xs text-amber-300">
						{t("Choose {n} cards to put on the bottom ({done} chosen).", {
							n: isDue,
							done: bottom.length,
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
				{hand.map((id, i) => {
					const c = cards[id];
					if (!c) return null;
					const chosen = bottom.includes(id);
					return (
						<button
							// Each mulligan deals again, also a card that happens to come back.
							key={`${mulligans}:${id}`}
							type="button"
							onClick={() => isDue !== 0 && toggle(id)}
							{...enlargeHandlers(id)}
							className={cn(
								"relative rounded-card transition",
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
							<DealtCard c={c} order={i} />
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
						void perform({ type: "mulligan" });
					}}
				>
					<Icon icon="lucide:refresh-cw" className="size-4" />
					{t("Mulligan")}
				</Button>
				<Button
					disabled={!ready}
					onClick={() => {
						void perform({ type: "keepHand", toBottom: bottom }).then(() => setBottom([]));
					}}
				>
					<Icon icon="lucide:check" className="size-4" />
					{t("Keep")}
				</Button>
			</div>
		</div>
	);
}
