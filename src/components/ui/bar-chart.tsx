import { type ReactNode, useMemo } from "react";

import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

/**
 * The design system's bar chart.
 *
 * ## Why it is not Recharts
 *
 * The visual language is that of the shadcn/ui charts —faint horizontal grid, bars in the
 * theme's accent with a rounded tip, spaced date axis, tooltip in a card—, but **without the
 * dependency**. Recharts weighs close to half a megabyte and brings an engine of scales,
 * axes and animations that is not used here: this is a single series, with no logarithmic
 * scales, no dual axes and no zoom. The alternative cost an `npm install` in a project that
 * already broke once from installing (see CLAUDE.md) and added surface to an application
 * whose selling point is that data does not leave the computer.
 *
 * If lines, areas or stacked series are ever needed, that is a different conversation and
 * then it is time to bring in the library.
 *
 * ## Decisions that in a data chart are not a matter of taste
 *
 * - **Bars start at zero.** No clipped scales turning a minimal difference into a visual
 *   disaster.
 * - **The top of the scale is rounded to a readable figure** (1, 2 or 5 times the relevant
 *   power of ten). A grid line at 0.0983 says nothing; one at 0.10 lets you estimate any
 *   bar at a glance.
 * - 🛑 **A zero is drawn as zero**: an empty gap above the baseline, with no minimums “so
 *   that something shows”. A drawing cannot assert a value that never existed.
 * - **Axis labels that do not fit are skipped** instead of shrinking or rotating them: an
 *   unreadable axis is worse than an axis with fewer marks.
 */

export interface BarDatum {
	/** Stable identifier of the bucket. */
	clave: string;
	/** What goes below the axis. Can be omitted on intermediate buckets. */
	etiqueta: string;
	valor: number;
	/** What is shown on mouse hover. If missing, the label is shown. */
	detalle?: ReactNode;
}

/**
 * Maximum width of a bar.
 *
 * 🛑 Without a cap, the bar takes up **its whole slot**, and the slot depends on how many
 * buckets there are: with 30 days they came out thin, but with 12 months the same chart drew
 * them a hundred pixels wide and it looked like something else (Claudio, 2026-08-11). A
 * bar's thickness means nothing —what means something is its height—, so it cannot change
 * with the chosen period. With a cap, the bar is centred in its slot and the chart looks
 * equally thin by day, week and month.
 */
const MAX_BAR_WIDTH = "max-w-6";

/** The most labels the bottom axis aims for. */
const MAX_LABELS = 12;

export function BarChart({
	datos: data,
	alto: height = "h-56",
	/** How many divisions the grid has, not counting the baseline. */
	divisiones: requestedDivisions = 4,
	/** How a vertical axis value is written. */
	formatearValor: formatValue = (v: number) => v.toFixed(2),
	/** Highlights the last bucket: in a time series it is “now”. */
	destacarUltimo: highlightLast = true,
	/** On pressing a bucket: what makes it up (the finance panel, Phase 4). Without this,
	 *  bars can only be inspected with the mouse. */
	onPulsar: onPress,
	enteros: wholeScale,
	className,
}: {
	datos: BarDatum[];
	alto?: string;
	divisiones?: number;
	formatearValor?: (v: number) => string;
	destacarUltimo?: boolean;
	onPulsar?: (key: string) => void;
	/** Make the divisions fall on whole numbers, with the value multiplied by this (1 for
	 *  counts, 100 for probabilities in %). */
	enteros?: number;
	className?: string;
}) {
	const ceiling = useMemo(() => niceCeiling(Math.max(0, ...data.map((d) => d.valor))), [data]);
	const divisions = wholeScale ? wholeDivisions(ceiling * wholeScale) : requestedDivisions;

	// One label out of every N, counting FROM THE END so that the last one —the most looked
	// at— always has its own. With twelve buckets or fewer they are all labelled; with thirty
	// days you get ten marks.
	const labelStep = Math.max(1, Math.ceil(data.length / MAX_LABELS));

	if (data.length === 0) return null;

	return (
		<div className={cn("flex w-full gap-2", className)}>
			{/* Vertical axis. It goes outside the bar area so that the grid and the
			          bars share exactly the same height and nothing gets misaligned. */}
			<div
				className={cn(
					"flex w-12 shrink-0 flex-col justify-between text-right text-[9px] tabular-nums text-muted-foreground/70",
					height,
				)}
			>
				{Array.from({ length: divisions + 1 }, (_, i) => (
					<span key={i} className="-translate-y-1 leading-none">
						{formatValue(ceiling - (ceiling / divisions) * i)}
					</span>
				))}
			</div>

			<div className="min-w-0 flex-1">
				<div className={cn("relative", height)}>
					{/* Grid: faint, only so a height can be estimated. The bottom line is
					              the base and is marked a notch stronger, because it is zero and
					              zero is not just another division. */}
					{Array.from({ length: divisions + 1 }, (_, i) => (
						<div
							key={i}
							className={cn(
								"absolute inset-x-0 border-t",
								i === divisions ? "border-border/50" : "border-border/25",
							)}
							style={{ top: `${(100 / divisions) * i}%` }}
						/>
					))}

					<div className="absolute inset-0 flex items-end gap-[2px]">
						{data.map((d, i) => {
							const last = i === data.length - 1;
							const height = ceiling > 0 && d.valor > 0 ? (d.valor / ceiling) * 100 : 0;
							return (
								<Tooltip key={d.clave}>
									<TooltipTrigger asChild>
										{/* The button takes up the FULL height even if the bar is zero:
										                        that way the mouse finds the bucket and it can be
										                        inspected like the others. */}
										<button
											type="button"
											className={cn(
												"group flex h-full min-w-0 flex-1 flex-col justify-end rounded-sm transition-colors hover:bg-muted/40",
												onPress ? "cursor-pointer" : "cursor-help",
											)}
											onClick={onPress ? () => onPress(d.clave) : undefined}
											aria-label={`${d.etiqueta}: ${formatValue(d.valor)}`}
										>
											<span
												className={cn(
													"mx-auto w-full rounded-t-[3px] transition-colors",
													MAX_BAR_WIDTH,
													highlightLast && last
														? "bg-primary"
														: "bg-primary/55 group-hover:bg-primary/85",
												)}
												style={{ height: `${height}%` }}
											/>
										</button>
									</TooltipTrigger>
									<TooltipContent className="text-[11px]">{d.detalle ?? d.etiqueta}</TooltipContent>
								</Tooltip>
							);
						})}
					</div>
				</div>

				{/* Bottom axis.
				            🛑 Each label is POSITIONED over the centre of its slot, not placed inside
				            it. The first version gave each one a cell as wide as its bar and, with
				            thirty days, “14 Aug” did not fit in forty pixels: the axis came out “14…”,
				            “18…”, unreadable. Since only one in every N is painted, the label can
				            spill over the empty slots next to it without stepping on anyone. */}
				<div className="relative mt-1.5 h-3">
					{data.map((d, i) =>
						(data.length - 1 - i) % labelStep === 0 ? (
							<span
								key={d.clave}
								className="absolute -translate-x-1/2 whitespace-nowrap text-[9px] leading-none text-muted-foreground"
								style={{ left: `${((i + 0.5) / data.length) * 100}%` }}
							>
								{d.etiqueta}
							</span>
						) : null,
					)}
				</div>
			</div>
		</div>
	);
}

/**
 * How many divisions so that each one is a whole number (ceiling 50 → 5 divisions of 10,
 * not 4 of 12.5).
 */
export function wholeDivisions(ceiling: number): number {
	const t = Math.round(ceiling * 1e6) / 1e6;
	return [4, 5, 2, 1].find((d) => Number.isInteger(t / d)) ?? 4;
}

/**
 * The top of the scale, rounded up to 1, 2 or 5 times its power of ten.
 *
 * It is what makes the grid readable: with a maximum of 0.0983 the divisions fall at 0.0246
 * and mean nothing; rounded to 0.10 they fall at 0.025 and anyone estimates a bar without
 * thinking.
 */
export function niceCeiling(maximum: number): number {
	if (!Number.isFinite(maximum) || maximum <= 0) return 1;
	const power = 10 ** Math.floor(Math.log10(maximum));
	const normalized = maximum / power;
	const step = normalized <= 1 ? 1 : normalized <= 2 ? 2 : normalized <= 5 ? 5 : 10;
	return step * power;
}
