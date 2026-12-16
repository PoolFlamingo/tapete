import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { Bracket } from "@/bindings/Bracket";
import type { BracketCut } from "@/bindings/BracketCut";
import type { BracketReport } from "@/bindings/BracketReport";
import type { CardCount } from "@/bindings/CardCount";
import type { DeckCard } from "@/bindings/DeckCard";
import type { DeckStats } from "@/bindings/DeckStats";
import type { GameList } from "@/bindings/GameList";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { WithHelp } from "@/components/with-help";
import { copyText } from "@/features/table/share";
import { call } from "@/lib/ipc";
import { localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { CardList, FilterBlock, selectInDeck } from "../parts";
import { BRACKETS } from "../texts";
import { ComboGroup } from "./combos";
import { ClockBlock, PowerBlock } from "./report";
import { bracketName, CONFIDENCE, RULES, tableText } from "./texts";

/** The color of each bracket, from calm to strong. */
const LEVEL_COLOR: Record<number, { bar: string; text: string }> = {
	1: { bar: "bg-emerald-600", text: "text-emerald-700 dark:text-emerald-400" },
	2: { bar: "bg-lime-600", text: "text-lime-700 dark:text-lime-400" },
	3: { bar: "bg-amber-500", text: "text-amber-700 dark:text-amber-400" },
	4: { bar: "bg-orange-500", text: "text-orange-700 dark:text-orange-400" },
	5: { bar: "bg-red-600", text: "text-red-700 dark:text-red-400" },
};

/** The bracket of the deck: what it is, why, what would lower it and how it plays. */
export function BracketTab({
	s,
	b,
	cards,
	list,
	deckId,
	onAgain,
}: {
	s: DeckStats;
	b: Bracket;
	cards: DeckCard[];
	list: GameList | null;
	deckId: string | null;
	/** Counts again; with `true`, also asks for the combos again. */
	onAgain: (refresh: boolean) => void;
}) {
	const { t, message } = useLang();
	const report = useReport(s, cards, list, deckId);
	const dismiss = deckId
		? (combo: string, dismissed: boolean) =>
				void call("combo_dismiss", { deck: deckId, combo, dismissed })
					.then(() => onAgain(false))
					.catch((e) => toast.error(message(e)))
		: null;
	const of = (w: string) => b.combos.filter((c) => c.weight === w);
	const text = tableText(t, b, report);
	return (
		<div className="flex flex-col gap-2.5">
			<Notices s={s} />
			<Verdict b={b} r={report} />

			<FilterBlock title={t("What decides it")}>
				{b.reasons.length === 0 ? (
					<p className="text-xs">
						{t(
							"Nothing raises it: no Game Changers, mass land denial, clear two-card combos or several extra turns.",
						)}
					</p>
				) : (
					b.reasons.map((x) => (
						<div key={x.rule} className="flex flex-col gap-0.5">
							<CardList
								title={t(RULES[x.rule])}
								cards={x.cards}
								openAtStart
								className={LEVEL_COLOR[b.level]?.bar}
							/>
							<p className="pl-5 text-[11px] text-muted-foreground">
								{x.allowed === 0
									? t("Bracket {b} allows none.", { b: b.level - 1 })
									: t("Bracket {b} allows {c} at most.", { b: b.level - 1, c: x.allowed })}
							</p>
						</div>
					))
				)}
			</FilterBlock>

			{b.cuts.length > 0 && (
				<FilterBlock title={t("To play in a lower bracket")}>
					{b.cuts.map((c) => (
						<Cut key={c.level} cut={c} />
					))}
				</FilterBlock>
			)}

			<FilterBlock title={t("Combos")} extra={<CombosState b={b} onAgain={onAgain} />}>
				<ComboGroup
					title={t("Two-card combos: at least bracket 4")}
					combos={of("counts")}
					onDismiss={dismiss}
					className={LEVEL_COLOR[4].text}
				/>
				<ComboGroup
					title={t("Doubtful: they don't count, but the table should know")}
					help={t(
						"They need something else to win, only slow the others down, or take your commander and two more cards.",
					)}
					combos={of("doubtful")}
					onDismiss={null}
				/>
				<ComboGroup
					title={t("Of three cards or more: the rules don't limit them")}
					combos={of("larger")}
					onDismiss={null}
					openAtStart={false}
				/>
				<CombosOnline onAgain={onAgain} />
			</FilterBlock>

			{report && (
				<div className="grid grid-cols-[minmax(0,1fr)] gap-2.5 md:grid-cols-[repeat(2,minmax(0,1fr))]">
					<ClockBlock r={report} />
					<PowerBlock r={report} />
				</div>
			)}

			<FilterBlock
				title={t("Tell your table")}
				extra={
					<Button
						size="xs"
						variant="outline"
						onClick={() =>
							void copyText(text).then((ok) =>
								ok ? toast.success(t("Copied")) : toast.error(t("It couldn't be copied.")),
							)
						}
					>
						<Icon icon="lucide:copy" />
						{t("Copy")}
					</Button>
				}
			>
				<p className="text-xs select-text">{text}</p>
			</FilterBlock>
		</div>
	);
}

/** How the deck plays, worked out apart each time what it depends on changes. */
function useReport(
	s: DeckStats,
	cards: DeckCard[],
	list: GameList | null,
	deckId: string | null,
): BracketReport | null {
	const [report, setReport] = useState<BracketReport | null>(null);
	useEffect(() => {
		// Each count (`s`) may bring other combos.
		void s;
		let isCurrent = true;
		call("deck_bracket_report", { cards, list, deck: deckId })
			.then((r) => isCurrent && setReport(r))
			.catch(() => isCurrent && setReport(null));
		return () => {
			isCurrent = false;
		};
	}, [s, cards, list, deckId]);
	return report;
}

/** What is wrong with the deck as a Commander one. */
function Notices({ s }: { s: DeckStats }) {
	const { t } = useLang();
	const size = s.problems.find((p) => p.code === "size");
	const illegal = s.legality.find((l) => l.format === "commander")?.offenders ?? [];
	if (!size && illegal.length === 0) return null;
	return (
		<div className="flex flex-col gap-1 rounded-lg border border-amber-600/40 p-2.5 text-xs text-amber-700 dark:text-amber-400">
			{size && (
				<p>
					{t("The deck has {a} cards and {e} are expected.", {
						a: size.current ?? 0,
						e: size.expected ?? 0,
					})}
				</p>
			)}
			{illegal.length > 0 && (
				<p>
					{t("Not legal: {c}", {
						c: illegal.slice(0, 12).join(", ") + (illegal.length > 12 ? "…" : ""),
					})}
				</p>
			)}
		</div>
	);
}

function Verdict({ b, r }: { b: Bracket; r: BracketReport | null }) {
	const { t, lang } = useLang();
	const color = LEVEL_COLOR[b.level];
	const one = new Intl.NumberFormat(localeOf(lang), { minimumFractionDigits: 1 });
	const sure = r && CONFIDENCE[r.confidence];
	const nearest = b.cuts[0];
	return (
		<section className="flex flex-col gap-2.5 rounded-lg border p-2.5">
			<div className="flex flex-wrap items-start gap-x-4 gap-y-2.5">
				<span className={cn("text-5xl leading-none font-bold tabular-nums", color?.text)}>
					{b.level}
				</span>
				<div className="flex min-w-48 flex-1 flex-col gap-1">
					<h3 className="text-base leading-tight font-semibold">{BRACKETS[b.level]?.name}</h3>
					<p className="text-[11px] text-muted-foreground">{t(BRACKETS[b.level]?.help ?? "")}</p>
				</div>
				{r && sure ? (
					<div className="flex w-full flex-wrap items-center gap-x-2.5 gap-y-1 sm:w-auto sm:flex-col sm:items-end">
						<WithHelp content={t(sure.help)}>
							<span
								className={cn(
									"rounded-full border px-2 py-0.5 text-[10px] font-semibold",
									sure.className,
								)}
							>
								{t(sure.name)}
							</span>
						</WithHelp>
						<span className="text-lg leading-tight font-semibold tabular-nums">
							{one.format(r.score)}{" "}
							<span className="text-xs font-normal text-muted-foreground">
								±{one.format(r.margin)}
							</span>
						</span>
						<span className="text-[10px] text-muted-foreground">{t("Power, out of 10")}</span>
					</div>
				) : (
					<Icon
						icon="lucide:loader-2"
						className="size-4 animate-spin self-center text-muted-foreground"
					/>
				)}
			</div>
			<div className="grid grid-cols-5 gap-1" aria-hidden>
				{[1, 2, 3, 4, 5].map((n) => (
					<div key={n} className="flex min-w-0 flex-col items-center gap-0.5">
						<div
							className={cn(
								"h-1.5 w-full rounded-full",
								LEVEL_COLOR[n].bar,
								n !== b.level && "opacity-25",
							)}
						/>
						<span
							className={cn(
								"max-w-full truncate text-[10px]",
								n === b.level ? "font-semibold" : "text-muted-foreground",
							)}
						>
							{n}
							<span className="hidden sm:inline">{bracketName(n).slice(1)}</span>
						</span>
					</div>
				))}
			</div>
			<div className="flex flex-wrap gap-1.5 text-[11px]">
				{r && r.playsLike !== b.level && (
					<span className="rounded-md bg-muted px-2 py-0.5">
						{t("Bracket {a} by the rules, plays like a {b}", { a: b.level, b: r.playsLike })}
					</span>
				)}
				{nearest && (
					<span className="rounded-md bg-muted px-2 py-0.5">
						{t("Bracket {b} without {n} cards", { b: nearest.level, n: nearest.total })}
					</span>
				)}
			</div>
		</section>
	);
}

/** What to take out to be in a lower bracket. It only says it: the deck is the person's. */
function Cut({ cut: c }: { cut: BracketCut }) {
	const { t } = useLang();
	const names = (v: CardCount[]) => v.map((x) => x.name).join(", ");
	const ids = [...c.remove, ...c.choose.flatMap((x) => x.from)].flatMap((x) => x.ids);
	return (
		<div className="flex min-w-0 flex-col gap-1 text-xs">
			<div className="flex items-center gap-2">
				<span className={cn("font-medium", LEVEL_COLOR[c.level]?.text)}>
					{t("Bracket {b} without {n} cards", { b: c.level, n: c.total })}
				</span>
				<WithTooltip content={t("Select these cards in the deck")}>
					<Button
						size="icon-xs"
						variant="ghost"
						className="ml-auto"
						disabled={ids.length === 0}
						aria-label={t("Select these cards in the deck")}
						onClick={() =>
							selectInDeck(ids, t("{n} cards selected: {filter}", { n: ids.length, filter: "" }))
						}
					>
						<Icon icon="lucide:mouse-pointer-click" />
					</Button>
				</WithTooltip>
			</div>
			<ul className="flex flex-col gap-0.5 text-[11px]">
				{c.remove.length > 0 && <li>{names(c.remove)}</li>}
				{c.choose.map((x) => (
					<li key={x.from[0]?.name ?? x.rule}>
						<span className="text-muted-foreground">{t("Any {c} of:", { c: x.count })}</span>{" "}
						{names(x.from)}
					</li>
				))}
			</ul>
		</div>
	);
}

/** How up to date the combos are, and looking for them again. */
function CombosState({ b, onAgain }: { b: Bracket; onAgain: (refresh: boolean) => void }) {
	const { t, lang } = useLang();
	const date = b.combosAsOf ? new Date(b.combosAsOf) : null;
	const isValid = date !== null && !Number.isNaN(date.getTime());
	let text = "";
	if (b.combosPending) text = t("Looking for combos…");
	else if (b.combosState === "unchecked") text = t("Not checked: there may be some");
	else if (b.combos.length === 0) text = t("No known combos");
	else if (isValid)
		text = t("Data of {d}", {
			d: date.toLocaleDateString(localeOf(lang), { dateStyle: "medium" }),
		});
	return (
		<div className="flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground">
			<span
				className={cn(
					"truncate",
					b.combosState === "unchecked" && !b.combosPending && "text-destructive",
				)}
			>
				{text}
			</span>
			<Button
				size="icon-xs"
				variant="ghost"
				disabled={b.combosPending}
				aria-label={t("Look for the combos again")}
				onClick={() => onAgain(true)}
			>
				<Icon icon="lucide:refresh-cw" className={cn(b.combosPending && "animate-spin")} />
			</Button>
		</div>
	);
}

/** Whose data it is, and the switch to not ask for it. */
function CombosOnline({ onAgain }: { onAgain: (refresh: boolean) => void }) {
	const { t, message } = useLang();
	const [isOn, setIsOn] = useState<boolean | null>(null);
	useEffect(() => {
		call("combos_online", {})
			.then(setIsOn)
			.catch(() => {});
	}, []);
	return (
		<div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 text-[11px] text-muted-foreground">
			<button
				type="button"
				className="underline underline-offset-2"
				onClick={() => void call("combo_open", { combo: null }).catch(() => {})}
			>
				{t("Combos from Commander Spellbook")}
			</button>
			<WithHelp
				content={t(
					"The identifiers of the deck's cards are sent to the Tapete server or, if it doesn't answer, to Commander Spellbook. Never the deck's name or who you are.",
				)}
			>
				<label className="ml-auto flex items-center gap-2" htmlFor="combos-online">
					{t("Look for combos online")}
					<Switch
						id="combos-online"
						checked={isOn ?? true}
						disabled={isOn === null}
						onCheckedChange={(online) => {
							setIsOn(online);
							call("combos_online_set", { online })
								.then(() => onAgain(false))
								.catch((e) => {
									setIsOn(!online);
									toast.error(message(e));
								});
						}}
					/>
				</label>
			</WithHelp>
		</div>
	);
}
