import { useState } from "react";
import type { BracketCombo } from "@/bindings/BracketCombo";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { selectInDeck } from "../parts";
import { OUTCOMES } from "./texts";

/** A combo: its cards, what it gives and what the person can say or do about it. */
export function ComboRow({
	combo: c,
	onDismiss,
}: {
	combo: BracketCombo;
	/** `null`: it does not count anyway (or the deck is not saved), so there is nothing to say. */
	onDismiss: ((dismissed: boolean) => void) | null;
}) {
	const { t } = useLang();
	const names = c.cards.map((x) => x.name).join(" + ");
	const outcome = OUTCOMES[c.outcome];
	return (
		<li
			className={cn(
				"flex min-w-0 flex-col gap-1 rounded-md border p-2 text-xs",
				c.dismissed && "opacity-60",
			)}
		>
			<div className="flex min-w-0 items-center gap-2">
				<Icon icon={outcome.icon} className="size-3.5 shrink-0 text-muted-foreground" />
				<span className={cn("min-w-0 flex-1 font-medium", c.dismissed && "line-through")}>
					{names}
				</span>
				<WithTooltip content={t("Select these cards in the deck")}>
					<Button
						size="icon-xs"
						variant="ghost"
						aria-label={t("Select these cards in the deck")}
						onClick={() =>
							selectInDeck(
								c.cards.flatMap((x) => x.ids),
								names,
							)
						}
					>
						<Icon icon="lucide:mouse-pointer-click" />
					</Button>
				</WithTooltip>
				<WithTooltip content={t("See it on Commander Spellbook")}>
					<Button
						size="icon-xs"
						variant="ghost"
						aria-label={t("See it on Commander Spellbook")}
						onClick={() => void call("combo_open", { combo: c.id }).catch(() => {})}
					>
						<Icon icon="lucide:external-link" />
					</Button>
				</WithTooltip>
			</div>
			<div className="flex flex-wrap items-center gap-x-2 gap-y-1 pl-5.5 text-[11px] text-muted-foreground">
				<span>{t(outcome.name)}</span>
				{c.mana > 0 && (
					<span className="inline-flex items-center gap-0.5 tabular-nums">
						<Icon icon="lucide:droplet" className="size-3" />
						{c.mana}
					</span>
				)}
				{/* Commander Spellbook's words, which are only in English. */}
				<span className="min-w-0 basis-full" lang="en">
					{c.results.slice(0, 4).join(", ")}
					{c.results.length > 4 && "…"}
				</span>
				{c.needs.length > 0 && (
					<span className="basis-full" lang="en">
						+ {c.needs.join(", ")}
					</span>
				)}
				{c.conditional && (
					<span className="basis-full">{t("It asks for something else too.")}</span>
				)}
				{c.landDenial && (
					<span className="basis-full text-destructive">
						{t("It denies lands en masse, which only fits in bracket 5.")}
					</span>
				)}
				{onDismiss && (
					<Button
						size="xs"
						variant="outline"
						className="h-6"
						onClick={() => onDismiss(!c.dismissed)}
					>
						<Icon icon={c.dismissed ? "lucide:undo-2" : "ph:hand-palm-bold"} />
						{c.dismissed ? t("Count it again") : t("It isn't intended")}
					</Button>
				)}
			</div>
		</li>
	);
}

/** A group of combos with its title; a long one opens on pressing it. */
export function ComboGroup({
	title,
	help,
	combos,
	onDismiss,
	openAtStart = true,
	className,
}: {
	title: string;
	help?: string;
	combos: BracketCombo[];
	onDismiss: ((id: string, dismissed: boolean) => void) | null;
	openAtStart?: boolean;
	className?: string;
}) {
	const { t } = useLang();
	const [isOpen, setIsOpen] = useState(openAtStart);
	const [all, setAll] = useState(false);
	if (combos.length === 0) return null;
	const shown = all ? combos : combos.slice(0, 12);
	return (
		<div className="flex flex-col gap-1.5">
			<button
				type="button"
				onClick={() => setIsOpen((o) => !o)}
				aria-expanded={isOpen}
				className="flex min-w-0 items-center gap-1.5 text-left text-xs"
			>
				<Icon
					icon="lucide:chevron-right"
					className={cn("size-3.5 shrink-0 transition-transform", isOpen && "rotate-90")}
				/>
				<span className={cn("min-w-0 font-medium", className)}>{title}</span>
				<span className="ml-auto font-mono text-[11px] tabular-nums text-muted-foreground">
					{combos.length}
				</span>
			</button>
			{isOpen && (
				<>
					{help && <p className="text-[11px] text-muted-foreground">{help}</p>}
					<ul className="grid grid-cols-[minmax(0,1fr)] gap-1.5 sm:grid-cols-[repeat(2,minmax(0,1fr))]">
						{shown.map((c) => (
							<ComboRow key={c.id} combo={c} onDismiss={onDismiss && ((d) => onDismiss(c.id, d))} />
						))}
					</ul>
					{shown.length < combos.length && (
						<Button size="xs" variant="ghost" className="self-start" onClick={() => setAll(true)}>
							{t("Show the other {n}", { n: combos.length - shown.length })}
						</Button>
					)}
				</>
			)}
		</div>
	);
}
