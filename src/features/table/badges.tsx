import { useShallow } from "zustand/react/shallow";
import type { CardView } from "@/bindings/CardView";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { NONE, useTable } from "@/stores/table-store";
import { useBumps } from "./card-fx";
import { LABEL_COLORS } from "./colors";
import {
	counterName,
	isTemporary,
	MANA_COLORS,
	manaOf,
	shortLabel,
	withoutTemporary,
} from "./counters";
import { seatName } from "./ghosts/logic";
import { LinkedCounters, PairBadge } from "./linked/badges";
import { linkedSum, traitsFromOthers } from "./linked/logic";
import { partnerOf } from "./linked/pairs";
import { LOYALTY } from "./loyalty/logic";
import { isMixed, pileSize } from "./piles";
import { ptOf } from "./pt";

/** The jump of a number that has just changed (`card-fx.ts` says which ones). */
const BUMP = "[animation:badge-bump_240ms_ease-out]";

/**
 * What is painted on top of a battlefield card: counters, changed power and
 * toughness, labels, keywords, stack count and the "Stolen" and "Copy" badges
 * (a token that copies another card).
 */
export function Badges({ c, me }: { c: CardView; me: number | null }) {
	const { t } = useLang();
	const pt = ptOf(c);
	const players = useTable((s) => s.players);
	const counters = Object.entries(c.counters);
	// What the linked effects give (`linked/badges.tsx`): it goes with the rest, with its link.
	const linked = c.linked ?? NONE;
	const sum = linkedSum(c.linked);
	const linkedTraits = traitsFromOthers(c, sum.traits);
	const doesNotUntap = c.doesNotUntap || sum.noUntap;
	const stolen = c.controller !== c.owner;
	const isCopy = c.isToken && c.copyOf !== null;
	const paired = useTable((s) => partnerOf(s.general?.pairs, c.id) !== null);
	const notes = useTable(
		useShallow((s) => (s.general?.notes ?? NONE).filter((n) => n.card === c.id)),
	);
	// What has just changed gives a small jump. A new `key` starts it, also if it was jumping.
	const bump = useBumps((s) => s[c.id]);
	const jumpKey = (kind: string) => (bump?.counters.includes(kind) ? `${kind}@${bump.at}` : kind);
	// Identical tokens (`amount`) or real cards piled under it.
	const pile = useTable((s) => pileSize(s, c));
	// Under it there are tokens with other things on them: what this one shows is only its own.
	const mixed = useTable((s) => pile > 1 && isMixed(s, c.id));
	return (
		<>
			{c.labels.length > 0 && (
				<div className="pointer-events-none absolute inset-x-0.5 top-[14%] flex flex-col items-center gap-0.5">
					{c.labels.map((e) => (
						<span
							key={e.text}
							className="max-w-full truncate rounded px-1 text-[9px] font-semibold text-white shadow"
							style={{ background: LABEL_COLORS[e.color] ?? "#78716c" }}
						>
							{e.text}
						</span>
					))}
				</div>
			)}
			{counters.length + linked.length > 0 && (
				<div className="pointer-events-none absolute inset-0 @container">
					<div className="pointer-events-none absolute top-1/2 left-0.5 flex -translate-y-1/2 flex-col gap-0.5">
						{counters.map(([kind, n]) => {
							const mana = manaOf(kind);
							return (
								<span
									key={jumpKey(kind)}
									className={cn(
										"flex w-max items-center gap-0.5 rounded-full bg-black/80 px-1.5 text-[10px] leading-4 font-bold whitespace-nowrap text-white ring-1",
										bump?.counters.includes(kind) && BUMP,
										isTemporary(kind) ? "ring-amber-300/80" : "ring-white/30",
									)}
								>
									{isTemporary(kind) && (
										<Icon icon="lucide:clock" className="size-2.5 text-amber-300" />
									)}
									{mana ? (
										<>
											<span
												className="size-2.5 rounded-full ring-1 ring-white/50"
												style={{ background: MANA_COLORS[mana] }}
											/>
											{n}
										</>
									) : withoutTemporary(kind) === LOYALTY ? (
										// Like the printed one: what matters is the number, also when it is 1.
										<>
											<Icon icon="ph:shield-fill" className="size-2.5 text-white/80" />
											{n}
										</>
									) : (
										<>
											<span className="@max-[96px]:hidden">{shortLabel(counterName(kind, t))}</span>
											<span className="hidden @max-[96px]:inline">
												{shortLabel(counterName(kind, t), 3)}
											</span>
											{n > 1 || kind.includes("/") ? ` ×${n}` : ""}
										</>
									)}
								</span>
							);
						})}
						{linked.length > 0 && <LinkedCounters linked={linked} />}
					</div>
				</div>
			)}
			{(stolen ||
				isCopy ||
				c.returnTo !== null ||
				doesNotUntap ||
				c.phasedOut ||
				paired ||
				notes.length > 0) && (
				// The two top corners, in a layer that measures the same as the card: `@max-…`
				// removes the text on a small card and `cqw` splits the width so that those on
				// one side never overlap those on the other.
				<div className="pointer-events-none absolute inset-0 @container">
					{(stolen || isCopy) && (
						// On the left and stacked, without overlapping each other. At the bottom they would
						// cover the power and toughness and the text of a small card.
						<div className="absolute top-0.5 left-0.5 flex max-w-[50cqw] flex-col items-start gap-0.5">
							{stolen && (
								<StatusLabel
									icon="lucide:hand"
									text={c.controller === me ? t("Stolen") : t("Lent")}
									className="bg-rose-600/90 text-white"
								/>
							)}
							{isCopy && (
								<StatusLabel
									icon="lucide:copy"
									text={t("Copy##noun")}
									className="bg-violet-600/90 text-white"
								/>
							)}
						</div>
					)}
					{(c.returnTo !== null || doesNotUntap || c.phasedOut || paired || notes.length > 0) && (
						// On the right, what lasts on the card: borrowed control, that it does not
						// untap, that it is paired or phased out, and its notes.
						<div className="absolute top-0.5 right-0.5 flex max-w-[45cqw] flex-col items-end gap-0.5">
							{c.returnTo !== null && (
								<StatusLabel
									icon="lucide:clock"
									text={seatName(useTable.getState(), c.returnTo, t)}
									className="bg-black/80 text-amber-300 ring-1 ring-amber-300/80"
								/>
							)}
							<div className="flex flex-wrap justify-end gap-0.5">
								{doesNotUntap && (
									<StatusBadge icon="game-icons:padlock" help={t("Doesn't untap")} />
								)}
								{paired && <PairBadge id={c.id} />}
								{c.phasedOut && <StatusBadge icon="game-icons:portal" help={t("Phase out")} />}
								{notes.length > 0 && (
									<Tooltip>
										<TooltipTrigger asChild>
											<span className="pointer-events-auto flex h-4 items-center gap-0.5 rounded-full bg-amber-300 px-1 text-[9px] font-bold text-black shadow ring-1 ring-black/30">
												<Icon icon="lucide:sticky-note" className="size-2.5" />
												{notes.length > 1 && notes.length}
											</span>
										</TooltipTrigger>
										<TooltipContent className="max-w-60 text-xs">
											{notes.map((n) => (
												<p key={n.id} className="break-words whitespace-pre-wrap">
													<span
														className="mr-1 inline-block size-2 rounded-full align-middle"
														style={{ background: players[n.author]?.color }}
													/>
													{n.text}
												</p>
											))}
										</TooltipContent>
									</Tooltip>
								)}
							</div>
						</div>
					)}
				</div>
			)}
			{c.keywords.length + linkedTraits.length > 0 && (
				<div className="pointer-events-none absolute inset-0 @container">
					<div className="absolute right-0.5 bottom-[22%] flex max-w-[70%] flex-wrap justify-end gap-0.5">
						{c.keywords.map((p) => (
							<span
								key={p}
								className={cn(
									"flex items-center gap-0.5 rounded bg-sky-700/90 px-1 text-[8px] leading-3 text-white",
									isTemporary(p) && "ring-1 ring-amber-300/80",
								)}
							>
								{isTemporary(p) && (
									<Icon icon="lucide:clock" className="size-2 shrink-0 text-amber-300" />
								)}
								{counterName(p, t)}
							</span>
						))}
						{linkedTraits.map(({ kind, temporary }) => (
							<span
								key={kind}
								className={cn(
									"flex items-center gap-0.5 rounded bg-emerald-800/90 px-1 text-[8px] leading-3 text-white @max-[96px]:hidden",
									temporary && "ring-1 ring-amber-300/80",
								)}
							>
								<Icon
									icon={temporary ? "lucide:clock" : "lucide:link-2"}
									className={cn(
										"size-2 shrink-0",
										temporary ? "text-amber-300" : "text-emerald-200",
									)}
								/>
								{counterName(kind, t)}
							</span>
						))}
						{/* On a small card they would cover the counters: only how many (the rest, enlarged). */}
						{linkedTraits.length > 0 && (
							<span className="hidden items-center gap-0.5 rounded bg-emerald-800/90 px-1 text-[9px] leading-3 font-bold text-white @max-[96px]:flex">
								<Icon icon="lucide:sparkles" className="size-2 text-emerald-200" />
								{linkedTraits.length}
							</span>
						)}
					</div>
				</div>
			)}
			{pt && (
				<span
					key={bump?.pt ? bump.at : "pt"}
					className={cn(
						"pointer-events-none absolute right-0.5 bottom-0.5 rounded px-1 text-[11px] font-bold tabular-nums",
						bump?.pt && BUMP,
						pt.changed ? "bg-amber-400 text-black" : "bg-black/75 text-white",
					)}
				>
					{pt.f}/{pt.r}
				</span>
			)}
			{pile > 1 && (
				<span className="pointer-events-none absolute -top-2 -right-2 rounded-full bg-primary px-1.5 text-[11px] font-bold text-primary-foreground shadow">
					×{pile}
					{mixed && " ≠"}
				</span>
			)}
			{c.ability && (
				<span className="pointer-events-none absolute inset-x-1 bottom-1 line-clamp-3 rounded bg-black/80 px-1 text-[9px] text-white">
					{c.ability}
				</span>
			)}
		</>
	);
}

/** A label with symbol and text; with a small card, only the symbol. */
function StatusLabel({ icon, text, className }: { icon: string; text: string; className: string }) {
	return (
		<span
			role="img"
			aria-label={text}
			className={cn(
				"flex max-w-full items-center gap-0.5 rounded px-1 py-px text-[8px] font-semibold",
				className,
			)}
		>
			<Icon icon={icon} className="size-2.5 shrink-0" />
			<span className="min-w-0 truncate @max-[96px]:hidden">{text}</span>
		</span>
	);
}

/** A lasting state of the card (does not untap, phased out), with its explanation. */
function StatusBadge({ icon, help }: { icon: string; help: string }) {
	return (
		<WithTooltip content={help}>
			<span className="pointer-events-auto flex size-4 items-center justify-center rounded-full bg-black/80 text-amber-300 shadow ring-1 ring-amber-300/80">
				<Icon icon={icon} className="size-2.5" />
			</span>
		</WithTooltip>
	);
}

/** A hand card shown to everyone (its owner's board and the others'). */
export function ShownMark({ className = "top-1 right-1" }: { className?: string }) {
	return (
		<span
			className={cn(
				"pointer-events-none absolute rounded-full bg-amber-400 p-0.5 text-black shadow",
				className,
			)}
		>
			<Icon icon="lucide:eye" className="size-3" />
		</span>
	);
}
