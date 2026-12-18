import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuRow } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { pendingItems, useFriends } from "@/stores/friends-store";
import { PresenceDot, usePresenceName } from "./presence";

function CountBadge({ n }: { n: number }) {
	if (n === 0) return null;
	return (
		<span className="absolute -top-1 -right-1 min-w-4 rounded-full bg-primary px-1 text-center text-[10px] leading-4 font-semibold text-primary-foreground tabular-nums">
			{n > 99 ? "99+" : n}
		</span>
	);
}

/** How my friends see me right now (null without friends turned on). */
function useMyPresence() {
	return useFriends((s) =>
		s.state?.active ? (s.state.away ? ("away" as const) : s.state.me.presence) : null,
	);
}

/** The entry to “Friends” in the top bar (desktop), with what is there to look at and my status. */
export function FriendsButton() {
	const { t } = useLang();
	const n = useFriends((s) => pendingItems(s.state));
	const presence = useMyPresence();
	const presenceName = usePresenceName();
	const label = [n > 0 ? `${t("Friends")}: ${n}` : t("Friends"), presence && presenceName(presence)]
		.filter(Boolean)
		.join(" · ");
	return (
		<WithTooltip content={label}>
			<Button
				size="icon-sm"
				variant="ghost"
				className="relative"
				aria-label={label}
				data-tutorial="friends"
				onClick={() => useFriends.getState().open()}
			>
				<Icon icon="lucide:users" className="size-4" />
				{presence && (
					<PresenceDot
						presence={presence}
						decorative
						className="absolute right-0.5 bottom-0.5 size-2.5 rounded-full bg-background"
					/>
				)}
				<CountBadge n={n} />
			</Button>
		</WithTooltip>
	);
}

/** The entry to “Friends” in the mobile “More” sheet. */
export function FriendsRow() {
	const { t } = useLang();
	const n = useFriends((s) => pendingItems(s.state));
	const presence = useMyPresence();
	return (
		<MenuRow
			icon="lucide:users"
			text={t("Friends")}
			onClick={() => useFriends.getState().open()}
			mark={
				presence && (
					<PresenceDot
						presence={presence}
						className="absolute -right-1 -bottom-1 rounded-full bg-background"
					/>
				)
			}
			extra={
				n > 0 ? (
					<span className="rounded-full bg-primary px-1.5 text-[10px] font-semibold text-primary-foreground tabular-nums">
						{n}
					</span>
				) : undefined
			}
		/>
	);
}

/** The dot on the mobile “More” when there is something about friends to look at. */
export function FriendsDot() {
	const n = useFriends((s) => pendingItems(s.state));
	if (n === 0) return null;
	return <span className="absolute -top-0.5 -left-1 size-2 rounded-full bg-primary" />;
}
