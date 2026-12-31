import { useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { DialogFooter } from "@/components/ui/dialog";
import { call } from "@/lib/ipc";
import { useFriends } from "@/stores/friends-store";

/**
 * **Consent before anything else** (plan D0): nothing of Friends goes to the Tapete server until the
 * person reads what is sent and accepts. Without accepting, everything else in the app stays the
 * same.
 */
export function Consent({ onError }: { onError: (e: unknown) => void }) {
	const { t, lang } = useLang();
	const [busy, setBusy] = useState(false);
	const accept = async () => {
		setBusy(true);
		try {
			useFriends.getState().set(await call("friends_enable"));
		} catch (e) {
			onError(e);
		} finally {
			setBusy(false);
		}
	};
	return (
		<div className="flex flex-col gap-2.5 text-xs">
			<p>
				{t(
					"To have friends, message each other and send invitations, the app uses the Tapete server. The game itself still goes straight from one device to another, without passing through it.",
				)}
			</p>
			<div className="grid gap-2.5 sm:grid-cols-2">
				<div className="flex flex-col gap-1.5 rounded-lg border p-2.5">
					<span className="flex items-center gap-1.5 font-medium">
						<Icon icon="lucide:upload" className="size-4 text-primary" />
						{t("Sent##what is sent")}
					</span>
					<ul className="list-disc space-y-1 pl-4 text-muted-foreground">
						<li>
							{t("Your nickname (the one you use for online play) and this device's public key.")}
						</li>
						<li>{t("Your platform and app version.")}</li>
						<li>{t("Who you're friends with and when you were last online.")}</li>
						<li>
							{t(
								"The status you show your friends and, unless you turn it off, the type of game you're in.",
							)}
						</li>
						<li>{t("Your messages, encrypted: the server can't read them.")}</li>
					</ul>
				</div>
				<div className="flex flex-col gap-1.5 rounded-lg border p-2.5">
					<span className="flex items-center gap-1.5 font-medium">
						<Icon icon="lucide:shield-check" className="size-4 text-primary" />
						{t("Not sent")}
					</span>
					<ul className="list-disc space-y-1 pl-4 text-muted-foreground">
						<li>{t("The text of your messages or your invitations.")}</li>
						<li>{t("Your decks, your cards or what happens in your games.")}</li>
						<li>{t("Your real name, your email or your contacts.")}</li>
					</ul>
				</div>
			</div>
			<p className="text-muted-foreground">
				{t(
					"Messages nobody picks up are deleted after 30 days. You can leave whenever you like from this same dialog and ask for everything to be deleted from the server.",
				)}
			</p>
			<DialogFooter className="items-center gap-2 sm:justify-between">
				<Button variant="link" size="sm" onClick={() => void call("friends_privacy", { lang })}>
					<Icon icon="lucide:external-link" className="size-4" />
					{t("Privacy policy")}
				</Button>
				<Button size="sm" onClick={() => void accept()} disabled={busy}>
					{busy && <Icon icon="lucide:loader-2" className="size-4 animate-spin" />}
					{t("Accept and continue")}
				</Button>
			</DialogFooter>
		</div>
	);
}
