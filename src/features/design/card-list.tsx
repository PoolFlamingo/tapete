import { useMemo, useState } from "react";
import type { DesignLang } from "@/bindings/DesignLang";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TouchHelp } from "@/components/touch-help";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { textsFor } from "@/lib/by-language";
import { useFormFactor } from "@/lib/form-factor";
import { encodeParams, thumbnailUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useExperimental } from "@/stores/experimental-store";
import { useUi } from "@/stores/ui-store";
import { type CardGroup, type DesignState, stateOf } from "./groups";

const STATES: Record<DesignState, { className: string }> = {
	unlinked: { className: "bg-muted text-muted-foreground" },
	undesigned: { className: "bg-muted text-foreground/70" },
	draft: { className: "bg-amber-500/15 text-amber-700 dark:text-amber-300" },
	ready: { className: "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300" },
};

/** The name a card is shown with: the design's one in the deck language and, without it, the
 *  Spanish or the original one. */
export function nameOf(g: CardGroup, lang: DesignLang, unnamed: string): string {
	const c = g.cards[0];
	const texts = c?.design?.faces[0]?.texts;
	return (texts && textsFor(texts, lang).name) || texts?.es.name || c?.meta.name || unnamed;
}

/** The deck's cards, one row per card (with its copies), and their status. */
export function CardList({
	groups,
	chosen: picked,
	onPick,
}: {
	groups: CardGroup[];
	chosen: string | null;
	onPick: (g: CardGroup) => void;
}) {
	const { t } = useLang();
	const { touch: isTouch } = useFormFactor();
	const settings = useDeck((s) => s.deck?.settings);
	const lang = settings?.designLang ?? "es";
	const experimental = useExperimental();
	const [filter, setFilter] = useState("");
	const label: Record<DesignState, string> = {
		unlinked: t("Not linked"),
		undesigned: t("No design"),
		draft: t("Draft"),
		ready: t("Ready"),
	};
	const visibleItems = useMemo(() => {
		const f = filter.trim().toLowerCase();
		if (!f) return groups;
		return groups.filter((g) => {
			const c = g.cards[0];
			const texts = c?.design?.faces[0]?.texts;
			// The name in any of the design's languages.
			const names = [c?.meta.name, ...Object.values(texts ?? {}).map((x) => x?.name)];
			return names.some((n) => n?.toLowerCase().includes(f));
		});
	}, [groups, filter]);
	const completed = groups.filter((g) => stateOf(g) === "ready").length;

	return (
		<div className="flex h-full flex-col gap-2.5 p-2.5" data-tutorial="design-list">
			<div className="relative">
				<Icon
					icon="lucide:search"
					className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
				/>
				<Input
					value={filter}
					onChange={(e) => setFilter(e.target.value)}
					placeholder={t("Search card…")}
					className="h-8 pl-7 text-xs"
				/>
			</div>
			<p className="text-[11px] text-muted-foreground">
				{t("{done} of {total} ready", { done: completed, total: groups.length })}
			</p>
			<ScrollArea className="min-h-0 flex-1">
				<ul className="flex flex-col gap-1 p-1 pr-2.5">
					{visibleItems.map((g) => {
						const c = g.cards[0];
						if (!c) return null;
						const state = stateOf(g);
						// In an experimental deck it can be said here which card it is.
						const toWrite = state === "unlinked" && experimental && !!c.front;
						const name = nameOf(g, lang, t("Unnamed card"));
						const row = (
							<button
								type="button"
								onClick={() =>
									toWrite
										? useUi.getState().open({ kind: "ownCard", id: c.id, design: true })
										: state !== "unlinked" && onPick(g)
								}
								disabled={state === "unlinked" && !toWrite}
								className={cn(
									"flex w-full items-center gap-2.5 rounded-md p-1.5 text-left hover:bg-muted disabled:cursor-not-allowed disabled:opacity-55",
									picked === g.key && "bg-muted ring-1 ring-primary/50",
								)}
							>
								<div className="aspect-[63/88] w-9 shrink-0 overflow-hidden rounded-[3px] bg-muted">
									{c.front && settings && (
										<img
											src={thumbnailUrl(
												c.front.blob,
												encodeParams(settings, c.edits, false, 0),
												146,
											)}
											alt=""
											loading="lazy"
											className="size-full object-cover"
										/>
									)}
								</div>
								<div className="min-w-0 flex-1">
									<div className="truncate text-xs font-medium">{name}</div>
									{c.design && c.meta.name && c.meta.name !== name && (
										<div className="truncate text-[10px] text-muted-foreground">{c.meta.name}</div>
									)}
									<div className="mt-0.5 flex items-center gap-1.5">
										<span
											className={cn(
												"rounded px-1.5 py-px text-[10px] font-medium",
												STATES[state].className,
											)}
										>
											{label[state]}
										</span>
										{g.cards.length > 1 && (
											<span className="text-[10px] text-muted-foreground">×{g.cards.length}</span>
										)}
									</div>
								</div>
								{state === "unlinked" && (
									<Icon
										icon={toWrite ? "game-icons:erlenmeyer" : "lucide:link-2-off"}
										className="size-3.5 text-muted-foreground"
									/>
								)}
							</button>
						);
						const unlinked = toWrite
							? t("Say which card it is to design it.")
							: isTouch
								? t(
										"Link it first to its Scryfall card (press and hold the card in the deck → “Link to a card…”).",
									)
								: t(
										"Link it to its Scryfall card first (right-click in the deck → “Link to a card…”).",
									);
						return (
							<li key={g.key}>
								{state === "unlinked" ? (
									<div className="flex items-center gap-1">
										<WithTooltip content={unlinked}>
											<span className="block min-w-0 flex-1">{row}</span>
										</WithTooltip>
										{/* There is no tooltip with a finger: the “ⓘ” next to it says the same. */}
										<TouchHelp>{unlinked}</TouchHelp>
									</div>
								) : (
									row
								)}
							</li>
						);
					})}
				</ul>
			</ScrollArea>
		</div>
	);
}
