import { useEffect } from "react";
import type { CardId } from "@/bindings/CardId";
import type { Hold } from "@/bindings/Hold";
import type { LinkedView } from "@/bindings/LinkedView";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { NONE, useTable } from "@/stores/table-store";
import { counterName } from "../counters";
import { useScreen } from "../screen";
import { mayManage } from "./access";
import { automatic, isOnBattlefield, reachedBy } from "./logic";
import {
	conditionText,
	givesText,
	LASTS_NAMES,
	loadSubtypes,
	TABLE_RULES,
	targetsText,
	useSubtypes,
} from "./names";
import * as op from "./operations";

const close = () => useScreen.getState().open(null);

/**
 * **The effects on the table**: what each card is giving and holding, to pause it, end it or give
 * back what it held, without the card going anywhere; and the rules that some permanents put on
 * the table and nobody applies but the players. With `card`, only what comes from it or
 * reaches it.
 */
export function TableEffectsDialog({ card }: { card: CardId | null }) {
	const { t, lang } = useLang();
	const linked = useTable((s) => s.general?.linked ?? NONE);
	const holds = useTable((s) => s.general?.holds ?? NONE);
	const cards = useTable((s) => s.cards);
	const highlight = useScreen((s) => s.setHighlightedEffect);
	useSubtypes((s) => s.names);
	useEffect(() => {
		void loadSubtypes(lang);
	}, [lang]);
	useEffect(() => () => highlight(null), [highlight]);

	const about = (l: LinkedView) =>
		card === null ||
		l.effect.source === card ||
		(cards[card]?.linked?.some((a) => a.effect === l.effect.id) ?? false);
	const effects = linked.filter(about);
	const held = holds.filter((h) => card === null || h.source === card);
	const rules =
		card !== null
			? []
			: Object.values(cards).flatMap((c) =>
					c && isOnBattlefield(c) && !c.faceDown && !c.phasedOut
						? (c.origin?.info.tableRules ?? []).map((rule) => ({ c, rule }))
						: [],
				);
	const byItself = automatic(cards).filter(
		(a) => card === null || a.source === card || a.cards.includes(card),
	);
	const nothing = effects.length + held.length + rules.length + byItself.length === 0;
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-lg" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>
						{card === null
							? t("Effects on the table")
							: t("Effects of {name}", { name: cards[card]?.origin?.name ?? t("a card") })}
					</DialogTitle>
					<DialogDescription>
						{t(
							"What cards give and hold while they are there. You can change it or end it without them leaving.",
						)}
					</DialogDescription>
				</DialogHeader>
				<DialogBody>
					<div className="flex flex-col gap-3 p-1">
						{nothing && (
							<p className="p-2.5 text-center text-xs text-muted-foreground">
								{t("There are no effects.")}
							</p>
						)}
						{held.length > 0 && (
							<ul className="flex flex-col gap-1.5">
								{held.map((h) => (
									<HoldRow key={h.id} h={h} />
								))}
							</ul>
						)}
						{effects.length > 0 && (
							<ul className="flex flex-col gap-1.5">
								{effects.map((l) => (
									<EffectRow key={l.effect.id} l={l} card={card} />
								))}
							</ul>
						)}
						{byItself.length > 0 && (
							<section className="flex flex-col gap-1.5">
								<h4 className="text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
									{t("The table counts it by itself")}
								</h4>
								<ul className="flex flex-col gap-1.5">
									{byItself.map((a) => (
										<li
											key={a.source}
											className="flex min-w-0 items-center gap-2.5 rounded-md border px-2.5 py-1.5 text-xs"
										>
											<Icon
												icon="lucide:wand-sparkles"
												className="size-4 shrink-0 text-emerald-500"
											/>
											<span className="flex min-w-0 flex-1 flex-col">
												<span className="font-semibold break-words">
													{a.traits.map((k) => counterName(k, t)).join(" · ")}
												</span>
												<span className="text-[11px] break-words text-muted-foreground">
													{`${cards[a.source]?.origin?.name ?? t("a card")} → ${a.cards
														.map((id) => cards[id]?.origin?.name ?? t("a card"))
														.join(", ")}`}
												</span>
											</span>
										</li>
									))}
								</ul>
							</section>
						)}
						{rules.length > 0 && (
							<section className="flex flex-col gap-1.5">
								<h4 className="text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
									{t("Other rules on the table")}
								</h4>
								<p className="text-[11px] text-muted-foreground">
									{t("Nobody applies these but you: tap one to read the card.")}
								</p>
								{rules.map(({ c, rule }) => (
									<button
										key={`${c.id}-${rule}`}
										type="button"
										onClick={() => useTable.getState().inspect(c.id)}
										className="flex min-w-0 items-center gap-2 rounded-md border px-2.5 py-1.5 text-left text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring"
									>
										<Icon
											icon={TABLE_RULES[rule]?.icon ?? "lucide:scroll"}
											className="size-4 shrink-0"
										/>
										<span className="flex min-w-0 flex-1 flex-col">
											<span className="truncate font-medium">{c.origin?.name}</span>
											<span className="truncate text-[11px] text-muted-foreground">
												{t(TABLE_RULES[rule]?.name ?? "Changes how something happens")}
											</span>
										</span>
									</button>
								))}
							</section>
						)}
					</div>
				</DialogBody>
				<DialogFooter>
					<Button size="sm" onClick={close}>
						{t("Close")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

function EffectRow({ l, card }: { l: LinkedView; card: CardId | null }) {
	const { t } = useLang();
	const e = l.effect;
	const cards = useTable((s) => s.cards);
	const highlighted = useScreen((s) => s.highlightedEffect === e.id);
	const highlight = useScreen((s) => s.setHighlightedEffect);
	const manages = useTable((s) => mayManage(s, e.author, e.source));
	const reached = reachedBy(cards, e.id);
	const suspended = !l.active;
	// Out of this card only: if the effect reaches it and it is one that can leave someone out.
	const removable =
		card !== null &&
		reached.includes(card) &&
		(e.to.type === "cards" || e.to.type === "group") &&
		(manages || cards[card]?.controller === useTable.getState().me);
	const except = e.to.type === "group" ? e.to.except : [];
	return (
		<li
			className={cn(
				"flex min-w-0 items-center gap-1 rounded-md border pr-1 text-xs transition-colors",
				highlighted && "border-primary bg-primary/10",
			)}
		>
			<button
				type="button"
				// touch: tapping the row lights up the cards it reaches (onClick), as when pointing at it.
				onPointerEnter={(ev) => ev.pointerType === "mouse" && highlight(e.id)}
				onPointerLeave={(ev) => ev.pointerType === "mouse" && highlight(null)}
				onFocus={() => highlight(e.id)}
				onClick={() => highlight(e.id)}
				className={cn(
					"flex min-w-0 flex-1 items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring",
					suspended && "opacity-60",
				)}
			>
				<Icon
					icon={suspended ? "lucide:pause" : "lucide:link-2"}
					className="size-4 shrink-0 text-emerald-500"
				/>
				<span className="flex min-w-0 flex-1 flex-col">
					<span className="font-semibold break-words">{givesText(e.gives, t)}</span>
					<span className="text-[11px] break-words text-muted-foreground">
						{e.source !== null && `${cards[e.source]?.origin?.name ?? t("a card")} → `}
						{targetsText(e.to, cards, t)}
						{reached.length > 0 && ` · ${t("Now: {n}", { n: reached.length })}`}
					</span>
					{reached.length === 0 && !suspended && e.to.type !== "nobody" && (
						<span className="text-[11px] break-words text-amber-600 dark:text-amber-300">
							{t("It reaches no card now.")}
						</span>
					)}
					<span className="text-[11px] break-words text-muted-foreground">
						{t(LASTS_NAMES[e.lasts.type])}
						{e.condition && ` · ${conditionText(e.condition, t)}`}
						{e.paused ? ` · ${t("paused")}` : suspended ? ` · ${t("doesn't count now")}` : ""}
					</span>
				</span>
			</button>
			{removable && (
				<WithTooltip content={t("Remove only from this card")}>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Remove only from this card")}
						onClick={() => card !== null && void op.takeOut(e.id, [card])}
					>
						<Icon icon="lucide:unlink" />
					</Button>
				</WithTooltip>
			)}
			{manages && (
				<>
					{except.length > 0 && (
						<WithTooltip content={t("Give it back to the ones left out")}>
							<Button
								size="icon-sm"
								variant="ghost"
								aria-label={t("Give it back to the ones left out")}
								onClick={() => void op.takeOut(e.id, except, true)}
							>
								<Icon icon="lucide:undo-2" />
							</Button>
						</WithTooltip>
					)}
					<WithTooltip content={t("Change the effect")}>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={t("Change the effect")}
							onClick={() =>
								useScreen.getState().open({ kind: "editEffect", id: e.id, from: card })
							}
						>
							<Icon icon="lucide:pencil" />
						</Button>
					</WithTooltip>
					<WithTooltip content={e.paused ? t("Resume") : t("Pause")}>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={e.paused ? t("Resume") : t("Pause")}
							onClick={() => void op.pause(e.id, !e.paused)}
						>
							<Icon icon={e.paused ? "lucide:play" : "lucide:pause"} />
						</Button>
					</WithTooltip>
					<WithTooltip content={t("End the effect")}>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={t("End the effect")}
							onClick={() => void op.unlink([e.id])}
						>
							<Icon icon="lucide:trash-2" />
						</Button>
					</WithTooltip>
				</>
			)}
		</li>
	);
}

function HoldRow({ h }: { h: Hold }) {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	const manages = useTable(
		(s) => mayManage(s, h.author, h.source) || h.cards.some((c) => s.cards[c.card]?.owner === s.me),
	);
	const names = h.cards.map((c) => cards[c.card]?.origin?.name ?? t("a card")).join(", ");
	const source = h.source === null ? null : (cards[h.source]?.origin?.name ?? t("a card"));
	return (
		<li
			className={cn(
				"flex min-w-0 flex-col gap-1.5 rounded-md border px-2.5 py-1.5 text-xs",
				h.released && "border-primary",
			)}
		>
			<span className="flex min-w-0 items-center gap-2.5">
				<Icon
					icon={h.kind === "exile" ? "game-icons:portal" : "lucide:hand"}
					className="size-4 shrink-0"
				/>
				<span className="flex min-w-0 flex-1 flex-col">
					<span className="font-semibold break-words">{names}</span>
					<span className="text-[11px] break-words text-muted-foreground">
						{h.released
							? t("It can come back from exile")
							: `${h.kind === "exile" ? t("Exiled") : t("Controlled")}${source ? ` · ${source}` : ""} · ${t(LASTS_NAMES[h.lasts.type])}`}
					</span>
				</span>
			</span>
			{manages && (
				<span className="flex flex-wrap gap-1.5">
					<Button
						size="sm"
						variant={h.released ? "default" : "outline"}
						onClick={() => void op.release(h.id, true)}
					>
						{h.kind === "exile" ? t("Bring back") : t("Give back##control")}
					</Button>
					<Button size="sm" variant="ghost" onClick={() => void op.release(h.id, false)}>
						{h.kind === "exile" ? t("Leave in exile") : t("Keep forever")}
					</Button>
				</span>
			)}
		</li>
	);
}

/** The exiled cards whose source is gone, for whoever may bring them back. */
export function ReleasedPrompt() {
	const { t } = useLang();
	const holds = useTable((s) => s.general?.holds ?? NONE);
	const cards = useTable((s) => s.cards);
	const me = useTable((s) => s.me);
	const table = useTable.getState();
	const mine = holds.filter(
		(h) =>
			h.released &&
			me !== null &&
			(mayManage(table, h.author, h.source) || h.cards.some((c) => cards[c.card]?.owner === me)),
	);
	if (mine.length === 0) return null;
	return mine.map((h) => (
		<div
			key={h.id}
			className="pointer-events-auto flex max-w-full flex-wrap items-center gap-2 rounded-xl border bg-card px-2.5 py-1.5 text-xs shadow-lg"
		>
			<Icon icon="game-icons:portal" className="size-4 shrink-0" />
			<span className="min-w-0 flex-1">
				{t("Can come back from exile: {names}", {
					names: h.cards.map((c) => cards[c.card]?.origin?.name ?? t("a card")).join(", "),
				})}
			</span>
			<Button size="sm" onClick={() => void op.release(h.id, true)}>
				{t("Bring back")}
			</Button>
			<Button size="sm" variant="ghost" onClick={() => void op.release(h.id, false)}>
				{t("Leave in exile")}
			</Button>
		</div>
	));
}
