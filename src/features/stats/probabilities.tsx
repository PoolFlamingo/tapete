import { useState } from "react";
import type { DeckStats } from "@/bindings/DeckStats";
import { useLang } from "@/components/language-provider";
import { BarChart } from "@/components/ui/bar-chart";
import {
	Select,
	SelectContent,
	SelectGroup,
	SelectItem,
	SelectLabel,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { cn } from "@/lib/utils";
import { FilterBlock, percent } from "./parts";
import { ROLES } from "./texts";

/** Turns shown in the calculator. */
const TURNS = 10;

/**
 * Cards seen on turn `turn` (0 = opening hand): going first there is no draw on turn 1. It is the
 * index of `bySeen` (0 = 7 cards).
 */
function turnIndex(turn: number, first: boolean) {
	if (turn === 0) return 0;
	return first ? turn - 1 : turn;
}

/** Draw probabilities: lands in hand, land drops and a calculator. */
export function ProbabilitiesTab({ s }: { s: DeckStats }) {
	const { t } = useLang();
	const p = s.probability;
	const options = [
		...p.roles.map((r) => ({
			value: `r:${r.key}`,
			texto: t("{filter} ({n} cards)", { filter: t(ROLES[r.key]?.name ?? r.key), n: r.copies }),
			prob: r,
		})),
		...p.cards.map((c) => ({
			value: `c:${c.key}`,
			texto: c.copies > 1 ? `${c.key} (×${c.copies})` : c.key,
			prob: c,
		})),
	];
	const [chosen, setChosen] = useState(options[0]?.value ?? "");
	const [first, setFirst] = useState(true);
	const [turn, setTurn] = useState(3);
	const current = options.find((o) => o.value === chosen) ?? options[0];
	const turnName = (n: number) => (n === 0 ? t("Opening hand") : t("Turn {n}", { n }));

	if (p.deckSize === 0) {
		return (
			<p className="py-10 text-center text-xs text-muted-foreground">{t("The deck is empty.")}</p>
		);
	}

	return (
		<div className="flex flex-col gap-2.5">
			<FilterBlock title={t("Draw calculator")}>
				<p className="text-[11px] text-muted-foreground">
					{t(
						"Chance of having drawn at least one copy by a given turn, with a {n}-card deck and a 7-card hand (no mulligan).",
						{ n: p.deckSize },
					)}
				</p>
				<div className="flex flex-wrap items-center gap-2">
					<Select value={current?.value} onValueChange={setChosen}>
						<SelectTrigger size="sm" className="h-7 w-72 max-w-full text-xs">
							<SelectValue />
						</SelectTrigger>
						<SelectContent>
							{p.roles.length > 0 && (
								<SelectGroup>
									<SelectLabel className="text-[10px]">{t("Roles")}</SelectLabel>
									{options
										.filter((o) => o.value.startsWith("r:"))
										.map((o) => (
											<SelectItem key={o.value} value={o.value} className="text-xs">
												{o.texto}
											</SelectItem>
										))}
								</SelectGroup>
							)}
							<SelectGroup>
								<SelectLabel className="text-[10px]">{t("Cards")}</SelectLabel>
								{options
									.filter((o) => o.value.startsWith("c:"))
									.map((o) => (
										<SelectItem key={o.value} value={o.value} className="text-xs">
											{o.texto}
										</SelectItem>
									))}
							</SelectGroup>
						</SelectContent>
					</Select>
					<Select value={String(turn)} onValueChange={(v) => setTurn(Number(v))}>
						<SelectTrigger size="sm" className="h-7 w-32 text-xs">
							<SelectValue />
						</SelectTrigger>
						<SelectContent>
							{Array.from({ length: TURNS + 1 }, (_, i) => (
								<SelectItem key={i} value={String(i)} className="text-xs">
									{turnName(i)}
								</SelectItem>
							))}
						</SelectContent>
					</Select>
					<ToggleGroup
						type="single"
						variant="outline"
						size="sm"
						value={first ? "play" : "draw"}
						onValueChange={(v) => v && setFirst(v === "play")}
					>
						<ToggleGroupItem value="play" className="h-7 px-2 text-[11px]">
							{t("On the play")}
						</ToggleGroupItem>
						<ToggleGroupItem value="draw" className="h-7 px-2 text-[11px]">
							{t("On the draw")}
						</ToggleGroupItem>
					</ToggleGroup>
				</div>
				{current && (
					<div className="grid items-center gap-2.5 sm:grid-cols-[10rem_1fr]">
						<div className="flex flex-col items-center justify-center rounded-lg bg-muted/50 p-2.5">
							<span className="text-3xl font-semibold tabular-nums">
								{percent(current.prob.bySeen[turnIndex(turn, first)] ?? 0)}
							</span>
							<span className="text-center text-[11px] text-muted-foreground">
								{t("{seen} cards seen", { seen: 7 + turnIndex(turn, first) })}
							</span>
						</div>
						<BarChart
							height="h-28"
							highlightLast={false}
							wholeSteps={100}
							formatValue={(v) => `${Math.round(v * 100)} %`}
							onPress={(key) => setTurn(Number(key))}
							data={Array.from({ length: TURNS + 1 }, (_, i) => ({
								key: String(i),
								label: i === 0 ? t("Hand") : `T${i}`,
								value: current.prob.bySeen[turnIndex(i, first)] ?? 0,
								detail: `${turnName(i)}: ${percent(current.prob.bySeen[turnIndex(i, first)] ?? 0)}`,
							}))}
						/>
					</div>
				)}
			</FilterBlock>

			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock
					title={t("Lands in the opening hand")}
					extra={
						<span className="text-[11px] text-muted-foreground">
							{t("{n} on average", { n: Math.round(p.expectedLands * 100) / 100 })}
						</span>
					}
				>
					<BarChart
						height="h-32"
						highlightLast={false}
						wholeSteps={100}
						formatValue={(v) => `${Math.round(v * 100)} %`}
						data={p.openingLands.map((v, k) => ({
							key: String(k),
							label: String(k),
							value: v,
							detail: t("{k} lands: {p}", { k, p: percent(v) }),
						}))}
					/>
					<p className="text-[11px] text-muted-foreground">
						{t("Hands with 2 to 4 lands: {p} · with 0-1 or 5+: {q}", {
							p: percent(p.openingLands.slice(2, 5).reduce((a, b) => a + b, 0)),
							q: percent(
								p.openingLands.slice(0, 2).reduce((a, b) => a + b, 0) +
									p.openingLands.slice(5).reduce((a, b) => a + b, 0),
							),
						})}
					</p>
				</FilterBlock>
				<FilterBlock title={t("Hitting land drops")}>
					<p className="text-[11px] text-muted-foreground">
						{t("Chance of having at least N lands on turn N.")}
					</p>
					<table className="w-full text-xs">
						<thead>
							<tr className="text-[10px] text-muted-foreground uppercase">
								<th className="py-1 text-left font-semibold">{t("Turn")}</th>
								<th className="py-1 text-right font-semibold">{t("On the play")}</th>
								<th className="py-1 text-right font-semibold">{t("On the draw")}</th>
							</tr>
						</thead>
						<tbody>
							{p.landDrops.map((d) => (
								<tr key={d.turn} className="border-t border-border/50">
									<td className="py-1">{t("Turn {n}", { n: d.turn })}</td>
									<td className={cn("py-1 text-right font-mono tabular-nums", tone(d.play))}>
										{percent(d.play)}
									</td>
									<td className={cn("py-1 text-right font-mono tabular-nums", tone(d.draw))}>
										{percent(d.draw)}
									</td>
								</tr>
							))}
						</tbody>
					</table>
				</FilterBlock>
			</div>
		</div>
	);
}

function tone(p: number) {
	if (p >= 0.8) return "text-green-700 dark:text-green-400";
	if (p >= 0.5) return "";
	return "text-muted-foreground";
}
