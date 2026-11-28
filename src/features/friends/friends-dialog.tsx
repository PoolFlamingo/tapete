import { useCallback, useEffect } from "react";
import { toast } from "sonner";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useFriends } from "@/stores/friends-store";
import { Consent } from "./consent";
import { Conversation } from "./conversation";
import { FriendList } from "./friend-list";

/**
 * **Friends** (Tapete plan, Phase D): without accepting, the consent screen (D0); afterwards, the
 * list (my code, add, requests, friends) or the conversation with one. Full screen on mobile.
 */
export function FriendsDialog() {
	const { t, message } = useLang();
	const isOpen = useFriends((s) => s.isOpen);
	const chat = useFriends((s) => s.chat);
	const state = useFriends((s) => s.state);
	const friend = chat ? (state?.friends.find((a) => a.key === chat) ?? null) : null;
	const active = state?.active ?? false;
	const onError = useCallback((e: unknown) => toast.error(message(e)), [message]);
	const onNotice = useCallback((text: string) => toast.success(text), []);

	// On open: catch up (what arrived while not looking).
	useEffect(() => {
		if (isOpen && active) void call("friends_sync").catch(() => {});
	}, [isOpen, active]);

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useFriends.getState().close()}>
			<AdaptiveDialog
				// Without accepting, sized to the text; the list and the chat, with a fixed height (it does
				// not jump when switching from one to the other).
				className={cn(
					"flex flex-col sm:max-w-lg",
					active ? "h-[min(42rem,88dvh)]" : "max-h-[88dvh]",
				)}
				unsavedChanges={false}
			>
				{/* In landscape with the keyboard only about 150 dp are left: what is left is for the chat. */}
				<DialogHeader className="landscape:[[data-form-factor=phone][data-keyboard]_&]:hidden">
					<DialogTitle className="flex items-center gap-1.5">
						<Icon icon="lucide:users" className="size-4 text-primary" />
						{t("Friends")}
					</DialogTitle>
					<DialogDescription className={active ? "sr-only" : undefined}>
						{t("Friends, encrypted messages and game invitations.")}
					</DialogDescription>
				</DialogHeader>
				{active && state?.error && (
					<div className="flex items-center gap-2 rounded-lg border border-amber-500/60 p-2 text-xs">
						<Icon icon="lucide:wifi-off" className="size-4 shrink-0 text-amber-500" />
						<span className="min-w-0 flex-1">{message(state.error)}</span>
						<Button
							size="xs"
							variant="outline"
							onClick={() => void call("friends_sync").catch(onError)}
						>
							{t("Retry")}
						</Button>
					</div>
				)}
				{!state || !active ? (
					<Consent onError={onError} />
				) : friend ? (
					<Conversation key={friend.key} friend={friend} onError={onError} />
				) : (
					<FriendList state={state} onError={onError} onNotice={onNotice} />
				)}
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * Passes Rust the texts of the system notifications, already translated (Rust writes no prose), at
 * startup and on language change.
 */
export function FriendNoticeTexts() {
	const { t } = useLang();
	useEffect(() => {
		void call("friends_texts", {
			texts: {
				title: "Tapete",
				messageFrom: t("Message from {nickname}", { nickname: "{nickname}" }),
				invitationFrom: t("{nickname} invites you to a game", { nickname: "{nickname}" }),
			},
		}).catch(() => {});
	}, [t]);
	return null;
}
