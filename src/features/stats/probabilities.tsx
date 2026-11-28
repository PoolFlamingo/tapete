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

/** Turnos que se enseñan en la calculadora. */
const TURNS = 10;

/**
 * Cartas vistas en el turno `turno` (0 = mano inicial): yendo primero no se
 * roba en el turno 1. Es el índice de `bySeen` (0 = 7 cartas).
 */
function turnIndex(turn: number, first: boolean) {
	if (turn === 0) return 0;
	return first ? turn - 1 : turn;
}

/** Probabilidades de robo: tierras en mano, caídas de tierra y una calculadora. */
export function ProbabilitiesTab({ s }: { s: DeckStats }) {
	const { t } = useLang();
	const p = s.probability;
	const options = [
		...p.roles.map((r) => ({
			valor: `r:${r.key}`,
			texto: t("{f} ({n} cartas)", { f: t(ROLES[r.key]?.nombre ?? r.key), n: r.copies }),
			prob: r,
		})),
		...p.cards.map((c) => ({
			valor: `c:${c.key}`,
			texto: c.copies > 1 ? `${c.key} (×${c.copies})` : c.key,
			prob: c,
		})),
	];
	const [chosen, setChosen] = useState(options[0]?.valor ?? "");
	const [first, setFirst] = useState(true);
	const [turn, setTurn] = useState(3);
	const current = options.find((o) => o.valor === chosen) ?? options[0];
	const turnName = (n: number) => (n === 0 ? t("Mano inicial") : t("Turno {n}", { n }));

	if (p.deckSize === 0) {
		return (
			<p className="py-10 text-center text-xs text-muted-foreground">{t("El deck está vacío.")}</p>
		);
	}

	return (
		<div className="flex flex-col gap-2.5">
			<FilterBlock titulo={t("Calculadora de robo")}>
				<p className="text-[11px] text-muted-foreground">
					{t(
						"Probabilidad de haber robado al menos una copia antes de un turno, con un mazo de {n} cartas y mano de 7 (sin mulligan).",
						{ n: p.deckSize },
					)}
				</p>
				<div className="flex flex-wrap items-center gap-2">
					<Select value={current?.valor} onValueChange={setChosen}>
						<SelectTrigger size="sm" className="h-7 w-72 max-w-full text-xs">
							<SelectValue />
						</SelectTrigger>
						<SelectContent>
							{p.roles.length > 0 && (
								<SelectGroup>
									<SelectLabel className="text-[10px]">{t("Funciones")}</SelectLabel>
									{options
										.filter((o) => o.valor.startsWith("r:"))
										.map((o) => (
											<SelectItem key={o.valor} value={o.valor} className="text-xs">
												{o.texto}
											</SelectItem>
										))}
								</SelectGroup>
							)}
							<SelectGroup>
								<SelectLabel className="text-[10px]">{t("Cartas")}</SelectLabel>
								{options
									.filter((o) => o.valor.startsWith("c:"))
									.map((o) => (
										<SelectItem key={o.valor} value={o.valor} className="text-xs">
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
							{t("Empiezo yo")}
						</ToggleGroupItem>
						<ToggleGroupItem value="draw" className="h-7 px-2 text-[11px]">
							{t("Empieza el rival")}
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
								{t("{v} cartas vistas", { v: 7 + turnIndex(turn, first) })}
							</span>
						</div>
						<BarChart
							alto="h-28"
							destacarUltimo={false}
							enteros={100}
							formatearValor={(v) => `${Math.round(v * 100)} %`}
							onPulsar={(key) => setTurn(Number(key))}
							datos={Array.from({ length: TURNS + 1 }, (_, i) => ({
								clave: String(i),
								etiqueta: i === 0 ? t("Mano") : `T${i}`,
								valor: current.prob.bySeen[turnIndex(i, first)] ?? 0,
								detalle: `${turnName(i)}: ${percent(current.prob.bySeen[turnIndex(i, first)] ?? 0)}`,
							}))}
						/>
					</div>
				)}
			</FilterBlock>

			<div className="grid gap-2.5 sm:grid-cols-2">
				<FilterBlock
					titulo={t("Tierras en la mano inicial")}
					extra={
						<span className="text-[11px] text-muted-foreground">
							{t("{n} de media", { n: Math.round(p.expectedLands * 100) / 100 })}
						</span>
					}
				>
					<BarChart
						alto="h-32"
						destacarUltimo={false}
						enteros={100}
						formatearValor={(v) => `${Math.round(v * 100)} %`}
						datos={p.openingLands.map((v, k) => ({
							clave: String(k),
							etiqueta: String(k),
							valor: v,
							detalle: t("{k} tierras: {p}", { k, p: percent(v) }),
						}))}
					/>
					<p className="text-[11px] text-muted-foreground">
						{t("Manos de 2 a 4 tierras: {p} · con 0-1 o 5+: {q}", {
							p: percent(p.openingLands.slice(2, 5).reduce((a, b) => a + b, 0)),
							q: percent(
								p.openingLands.slice(0, 2).reduce((a, b) => a + b, 0) +
									p.openingLands.slice(5).reduce((a, b) => a + b, 0),
							),
						})}
					</p>
				</FilterBlock>
				<FilterBlock titulo={t("Llegar a las tierras de cada turno")}>
					<p className="text-[11px] text-muted-foreground">
						{t("Probabilidad de tener al menos N tierras en el turno N.")}
					</p>
					<table className="w-full text-xs">
						<thead>
							<tr className="text-[10px] text-muted-foreground uppercase">
								<th className="py-1 text-left font-semibold">{t("Turno")}</th>
								<th className="py-1 text-right font-semibold">{t("Empiezo yo")}</th>
								<th className="py-1 text-right font-semibold">{t("Empieza el rival")}</th>
							</tr>
						</thead>
						<tbody>
							{p.landDrops.map((d) => (
								<tr key={d.turn} className="border-t border-border/50">
									<td className="py-1">{t("Turno {n}", { n: d.turn })}</td>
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
