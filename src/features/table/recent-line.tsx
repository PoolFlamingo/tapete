import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { eventText, textParts } from "./event-texts";
import { recentFor } from "./recent";
import { useScreen } from "./screen";

/**
 * The line under a player's name: the last thing they did, in the log's own words (`eventText`).
 * Tapping it opens the log filtered to that player. It is empty until they do something.
 * `plain` is the non-clickable version (inside a miniature, which is already a button).
 */
export function RecentLine({
	player,
	plain = false,
	className,
}: {
	player: number;
	plain?: boolean;
	className?: string;
}) {
	const { t } = useLang();
	const last = useTable((s) => recentFor(s.log, player).last);
	const cards = useTable((s) => s.cards);
	const players = useTable((s) => s.players);
	if (!last) return null;
	// No markup: a plain phrase, with the card names as text.
	const text = textParts(eventText(last, { cards, players }, t, true))
		.map((p) => (typeof p === "string" ? p : "ghost" in p ? p.ghost : p.name))
		.join("");
	const cls = cn("block max-w-full truncate text-[10px] leading-tight text-white/80", className);
	if (plain) return <span className={cls}>{text}</span>;
	return (
		<button
			type="button"
			onClick={() => useScreen.getState().openLog({ player })}
			className={cn(cls, "pointer-events-auto text-left hover:text-white")}
		>
			{text}
		</button>
	);
}
