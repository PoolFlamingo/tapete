import type { AppliedEffect } from "@/bindings/AppliedEffect";
import type { CardId } from "@/bindings/CardId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { counterName } from "../counters";
import { linkedSum } from "./logic";
import { appliedText } from "./names";

const signed = (n: number) => (n >= 0 ? `+${n}` : `${n}`);

/**
 * **The badges of the linked effects** on a card, with a link (or a clock if they are only for a
 * while): what changes its power and toughness and the counters, on the left with the real
 * counters. One per kind, however many effects it comes from.
 */
export function LinkedCounters({ linked }: { linked: readonly AppliedEffect[] }) {
	const { t } = useLang();
	const s = linkedSum(linked);
	const rows: { key: string; text: string; temporary: boolean }[] = [];
	if (s.base) rows.push({ key: "base", text: `${s.base[0]}/${s.base[1]}`, temporary: false });
	if (s.power !== 0 || s.toughness !== 0)
		rows.push({
			key: "pt",
			text: `${signed(s.power)}/${signed(s.toughness)}`,
			temporary: s.temporary,
		});
	for (const c of s.counters)
		rows.push({
			key: c.kind,
			text: `${counterName(c.kind, t).slice(0, 8)}${c.n !== 1 ? ` ×${c.n}` : ""}`,
			temporary: c.temporary,
		});
	return rows.map((r) => (
		<span
			key={r.key}
			className={cn(
				"flex w-fit items-center gap-0.5 rounded-full bg-emerald-950/90 px-1.5 text-[10px] leading-4 font-bold whitespace-nowrap text-white ring-1",
				r.temporary ? "ring-amber-300/80" : "ring-emerald-400/80",
			)}
		>
			<Icon
				icon={r.temporary ? "lucide:clock" : "lucide:link-2"}
				className={cn("size-2.5", r.temporary ? "text-amber-300" : "text-emerald-300")}
			/>
			{r.text}
		</span>
	));
}

/** What each effect gives to a card and where it comes from, for the enlarged card. */
export function LinkedBreakdown({ linked }: { linked: readonly AppliedEffect[] }) {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	const name = (id: CardId | null) =>
		id === null ? null : (cards[id]?.origin?.name ?? t("a card"));
	return (
		<div className="flex flex-col gap-0.5 border-t border-white/10 pt-1">
			{linked.map((a) => {
				const from = name(a.source);
				return (
					<span key={a.effect} className="flex items-start gap-1">
						<Icon
							icon={a.temporary ? "lucide:clock" : "lucide:link-2"}
							className={cn(
								"mt-0.5 size-3 shrink-0",
								a.temporary ? "text-amber-300" : "text-emerald-300",
							)}
						/>
						<span className="min-w-0">
							<b>{appliedText(a, t)}</b>
							{from && <span className="text-white/70"> · {from}</span>}
						</span>
					</span>
				);
			})}
		</div>
	);
}
