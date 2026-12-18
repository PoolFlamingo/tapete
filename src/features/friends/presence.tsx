import type { FriendPresence } from "@/bindings/FriendPresence";
import type { FriendView } from "@/bindings/FriendView";
import type { Playing } from "@/bindings/Playing";
import type { Presence } from "@/bindings/Presence";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { useTyping } from "@/stores/friends-store";
import { seenAgo } from "./last-seen";

/** Any status: what I choose (with “invisible”) or how a friend is seen (with “offline”). */
export type AnyPresence = Presence | FriendPresence;

/** The name of each status. */
export function usePresenceName(): (p: AnyPresence) => string {
	const { t } = useLang();
	return (p) =>
		({
			online: t("Online"),
			away: t("Away"),
			busy: t("Do not disturb"),
			invisible: t("Invisible"),
			offline: t("Offline"),
		})[p];
}

/** Not only the colour tells them apart: each has its shape, like in Discord. */
const LOOKS: Record<AnyPresence, { icon: string; color: string }> = {
	online: { icon: "ph:circle-fill", color: "text-emerald-500" },
	away: { icon: "ph:moon-fill", color: "text-amber-500" },
	busy: { icon: "ph:minus-circle-fill", color: "text-red-500" },
	invisible: { icon: "ph:circle-dashed-bold", color: "text-muted-foreground" },
	offline: { icon: "ph:circle-bold", color: "text-muted-foreground/60" },
};

/** The little sign of a status. `decorative`: its name is already written next to it. */
export function PresenceDot({
	presence,
	decorative = false,
	className,
}: {
	presence: AnyPresence;
	decorative?: boolean;
	className?: string;
}) {
	const name = usePresenceName();
	const { icon, color } = LOOKS[presence];
	// The colour goes on the drawing: menus and selects grey out an icon without one of its own.
	const drawing = <Icon icon={icon} className={cn("size-full", color)} />;
	const classes = cn("inline-flex size-3 shrink-0", className);
	if (decorative) return <span className={classes}>{drawing}</span>;
	return (
		<span className={classes} role="img" aria-label={name(presence)}>
			{drawing}
		</span>
	);
}

/** The game someone is in: “Online multiplayer · 2v2”. */
export function usePlayingName(): (p: Playing) => string {
	const { t } = useLang();
	return (p) => {
		const kind = {
			solo: t("Solo"),
			local: t("Local multiplayer"),
			online: t("Online multiplayer"),
		}[p.kind];
		const mode =
			p.mode &&
			{
				"1v1": "1v1",
				"2v2": "2v2",
				"3v3": "3v3",
				teams: t("Teams"),
				ffa: t("Free-for-all"),
			}[p.mode];
		return mode ? `${kind} · ${mode}` : kind;
	};
}

/**
 * What goes under a friend's name: “typing…” or their name (if I gave them another), their status
 * and when they were seen; and below, the game they are in or, if they are in none, their text.
 */
export function FriendStatus({ friend }: { friend: FriendView }) {
	const { t, lang } = useLang();
	const presenceName = usePresenceName();
	const playingName = usePlayingName();
	const isTyping = useTyping(friend.key);
	const offline = friend.presence === "offline";
	const seen = offline ? seenAgo(friend.seen, localeOf(lang)) : null;
	const first = [
		friend.alias ? friend.nickname : null,
		offline || friend.presence === "online" ? null : presenceName(friend.presence),
		seen ? t("Seen {when}", { when: seen }) : null,
	]
		.filter(Boolean)
		.join(" · ");
	return (
		<>
			{isTyping ? (
				<span className="truncate text-[11px] text-primary">{t("Typing…")}</span>
			) : (
				first && <span className="truncate text-[11px] text-muted-foreground">{first}</span>
			)}
			{friend.game ? (
				<span className="flex min-w-0 items-center gap-1 text-[11px] text-primary">
					<Icon icon="game-icons:card-play" className="size-3.5 shrink-0" />
					<span className="truncate">
						{t("Playing: {game}", { game: playingName(friend.game) })}
					</span>
				</span>
			) : (
				friend.statusText && (
					<span className="truncate text-[11px] text-foreground/80 italic">
						{friend.statusText}
					</span>
				)
			)}
		</>
	);
}
