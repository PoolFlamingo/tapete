import { type ReactNode, useMemo } from "react";

import { niceCeiling, wholeDivisions } from "@/components/ui/bar-chart";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

/**
 * Stacked bars with the same language as `BarChart` (faint grid, scale from zero with a
 * readable ceiling, thin bars with a width cap), for when each bucket is split into parts:
 * the mana curve by type.
 *
 * The caller sets the part colours (Tailwind classes), because they have meaning (a card
 * type, a mana colour) and do not depend on the theme. The legend goes separately
 * (`StackedLegend`) so it can be placed wherever suits.
 */

export interface StackedPart {
	key: string;
	value: number;
	/** Background class of the part (`bg-emerald-500`). */
	className: string;
}

export interface StackedColumn {
	key: string;
	label: string;
	parts: StackedPart[];
	/** What shows on mouse hover over the whole bucket. */
	detail?: ReactNode;
}

export function StackedChart({
	data,
	height = "h-48",
	formatValue = (v: number) => String(Math.round(v)),
	className,
}: {
	data: StackedColumn[];
	height?: string;
	formatValue?: (v: number) => string;
	className?: string;
}) {
	const ceiling = useMemo(
		() => niceCeiling(Math.max(0, ...data.map((d) => d.parts.reduce((s, p) => s + p.value, 0)))),
		[data],
	);
	// These are counts: whole divisions.
	const divisions = wholeDivisions(ceiling);
	if (data.length === 0) return null;

	return (
		<div className={cn("flex w-full gap-2", className)}>
			<div
				className={cn(
					"flex w-8 shrink-0 flex-col justify-between text-right text-[9px] tabular-nums text-muted-foreground/70",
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
					<div className="absolute inset-0 flex items-end gap-1">
						{data.map((d) => {
							const total = d.parts.reduce((s, p) => s + p.value, 0);
							return (
								<Tooltip key={d.key}>
									<TooltipTrigger asChild>
										<button
											type="button"
											className="group flex h-full min-w-0 flex-1 cursor-help flex-col items-center justify-end rounded-sm transition-colors hover:bg-muted/40"
											aria-label={`${d.label}: ${formatValue(total)}`}
										>
											<span
												className="relative w-full max-w-10"
												style={{ height: ceiling > 0 ? `${(total / ceiling) * 100}%` : 0 }}
											>
												{/* The total, above the bar (outside its height, so that
												    the bar measures what it is worth). */}
												{total > 0 && (
													<span className="absolute inset-x-0 bottom-full mb-0.5 text-center text-[9px] leading-none tabular-nums text-muted-foreground">
														{formatValue(total)}
													</span>
												)}
												<span className="flex size-full flex-col-reverse overflow-hidden rounded-t-[3px]">
													{d.parts
														.filter((p) => p.value > 0)
														.map((p) => (
															<span
																key={p.key}
																className={cn(
																	"w-full opacity-85 group-hover:opacity-100",
																	p.className,
																)}
																style={{ height: `${(p.value / total) * 100}%` }}
															/>
														))}
												</span>
											</span>
										</button>
									</TooltipTrigger>
									<TooltipContent className="text-[11px]">{d.detail ?? d.label}</TooltipContent>
								</Tooltip>
							);
						})}
					</div>
				</div>
				<div className="mt-1.5 flex gap-1">
					{data.map((d) => (
						<span
							key={d.key}
							className="flex-1 text-center text-[9px] leading-none text-muted-foreground"
						>
							{d.label}
						</span>
					))}
				</div>
			</div>
		</div>
	);
}

export function StackedLegend({
	elementos: items,
}: {
	elementos: { key: string; label: string; className: string }[];
}) {
	return (
		<div className="flex flex-wrap gap-x-3 gap-y-1">
			{items.map((e) => (
				<span key={e.key} className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
					<span className={cn("size-2.5 rounded-[3px]", e.className)} />
					{e.label}
				</span>
			))}
		</div>
	);
}
