import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { FriendPresence } from "@/bindings/FriendPresence";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { PresenceDot } from "@/features/friends/presence";
import { call } from "@/lib/ipc";
import { friendName, useFriends } from "@/stores/friends-store";

/** Who is worth inviting first. */
const ORDER: Record<FriendPresence, number> = { online: 0, away: 1, busy: 2, offline: 3 };

/**
 * **Invite friends to the game** from the waiting room, as on Steam: each friend with their button,
 * the available ones first (do not disturb, after them). The invitation is an encrypted message with the code without IP
 * (`friends_invite`, `net::code::relay_only`); the friend presses "Join" and comes in with their deck.
 * If you got here with "Invite to a game" from Friends (`inviteTo`), that invitation goes out by itself.
 */
export function InviteFriends({ code }: { code: string }) {
	const { t, lang, message: errorMessage } = useLang();
	const state = useFriends((s) => s.state);
	const inviteTo = useFriends((s) => s.inviteTo);
	const [invited, setInvited] = useState<Set<string>>(() => new Set());
	const [sending, setSending] = useState<string | null>(null);

	const invite = async (key: string) => {
		setSending(key);
		try {
			const r = await call("friends_invite", { key: key, code: code });
			if (r.error) throw r.error;
			setInvited((s) => new Set(s).add(key));
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setSending(null);
		}
	};

	// The one requested from Friends, as soon as there is a code. It is read and cleared from the store at
	// once (not from what this render saw): an effect running twice does not send it twice.
	useEffect(() => {
		const key = useFriends.getState().inviteTo;
		if (!key) return;
		useFriends.getState().requestInvite(null);
		void invite(key);
	}, [inviteTo]);

	if (!state?.active) return null;
	const friends = state.friends
		.filter((a) => a.keyValid)
		.sort(
			(a, b) =>
				ORDER[a.presence] - ORDER[b.presence] || friendName(a).localeCompare(friendName(b), lang),
		);
	if (friends.length === 0) return null;

	return (
		<div className="flex flex-col gap-1.5">
			<span className="text-xs font-medium">{t("Invite friends")}</span>
			<div className="flex flex-col gap-1">
				{friends.map((a) => {
					const done = invited.has(a.key);
					return (
						<div
							key={a.key}
							className="flex min-h-9 items-center gap-2 rounded-lg border px-2 py-1"
						>
							<PresenceDot presence={a.presence} />
							<span className="min-w-0 flex-1 truncate text-xs">{friendName(a)}</span>
							<Button
								size="sm"
								variant={done ? "ghost" : "outline"}
								disabled={sending !== null}
								onClick={() => void invite(a.key)}
							>
								{sending === a.key ? (
									<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
								) : (
									<Icon icon={done ? "lucide:check" : "lucide:send"} className="size-3.5" />
								)}
								{done ? t("Invited") : t("Invite")}
							</Button>
						</div>
					);
				})}
			</div>
		</div>
	);
}
