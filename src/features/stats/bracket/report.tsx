import type { BracketReport } from "@/bindings/BracketReport";
import { useLang } from "@/components/language-provider";
import { localeOf } from "@/lib/languages";
import { FilterBlock, FriendList, StatFigure } from "../parts";
import { PARTS, turnText, WINS } from "./texts";

/** How fast it wins with nobody in the way. */
export function ClockBlock({ r }: { r: BracketReport }) {
	const { t, lang } = useLang();
	const c = r.clock;
	const best = (turn: number | null) => t("Best draws: {t}", { t: turnText(t, turn) });
	const gaps = c.unknownPower + c.unknownCards;
	return (
		<FilterBlock title={t("How it wins")}>
			<div className="grid grid-cols-[repeat(2,minmax(0,1fr))] gap-2.5">
				<StatFigure
					title={t("First opponent out")}
					value={turnText(t, c.firstOut)}
					note={best(c.firstOutFast)}
				/>
				<StatFigure
					title={t("Whole table out")}
					value={turnText(t, c.tableOut)}
					note={best(c.tableOutFast)}
				/>
			</div>
			{c.winsBy.length > 0 && (
				<FriendList
					width="9rem"
					rows={c.winsBy
						.map((w) => ({ k: w.by, n: Math.round(w.share * 100), txt: t(WINS[w.by]) }))
						.filter((w) => w.n > 0)}
					format={(n) => (n / 100).toLocaleString(localeOf(lang), { style: "percent" })}
				/>
			)}
			{c.loopReady !== null && (
				<p className="text-[11px] text-muted-foreground">
					{t("An endless loop is ready on turn {n}; it's taken to win two turns later.", {
						n: String(c.loopReady),
					})}
				</p>
			)}
			<p className="text-[11px] text-muted-foreground">
				{t(
					"The middle one of a thousand games played without blocks or removal: real ones take longer. Locks, equipment and engines of several cards aren't played.",
				)}
				{gaps > 0 && ` ${t("{n} cards couldn't be worked out.", { n: gaps })}`}
			</p>
		</FilterBlock>
	);
}

/** What the score is made of. */
export function PowerBlock({ r }: { r: BracketReport }) {
	const { t, lang } = useLang();
	const one = new Intl.NumberFormat(localeOf(lang), { minimumFractionDigits: 1 });
	return (
		<FilterBlock title={t("What the power is made of")}>
			<div className="flex flex-col gap-1">
				{r.parts.map((p) => (
					<div
						key={p.part}
						className="grid grid-cols-[minmax(0,9rem)_minmax(0,1fr)_2rem] items-center gap-2 text-xs"
					>
						<span className="truncate">
							{t(PARTS[p.part])}{" "}
							<span className="text-[10px] text-muted-foreground tabular-nums">
								{p.weight.toLocaleString(localeOf(lang), { style: "percent" })}
							</span>
						</span>
						<div className="h-2 overflow-hidden rounded-full bg-muted">
							<div
								className="h-full rounded-full bg-primary"
								style={{ width: `${p.score * 10}%` }}
							/>
						</div>
						<span className="text-right font-mono text-[11px] tabular-nums">
							{one.format(p.score)}
						</span>
					</div>
				))}
			</div>
			<p className="text-[11px] text-muted-foreground">
				{t("It's an estimate of ours, from 1 to 10. It never changes the bracket.")}
			</p>
		</FilterBlock>
	);
}
