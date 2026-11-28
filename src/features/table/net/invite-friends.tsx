import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { friendName, useFriends } from "@/stores/friends-store";

/**
 * **Invite friends to the game** from the waiting room, as on Steam: each friend with their button,
 * the connected ones first. The invitation is an encrypted message with the code without IP
 * (`friends_invite`, `net::code::relay_only`); the friend presses "Join" and comes in with their deck.
 * If you got here with "Invite to a game" from Friends (`invitarA`), that invitation goes out by itself.
 */
export function InviteFriends({ codigo: code }: { codigo: string }) {
	const { t, lang, mensaje: errorMessage } = useLang();
	const state = useFriends((s) => s.estado);
	const inviteTo = useFriends((s) => s.invitarA);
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
		const key = useFriends.getState().invitarA;
		if (!key) return;
		useFriends.getState().pedirInvitar(null);
		void invite(key);
		// biome-ignore lint/correctness/useExhaustiveDependencies: once per request.
	}, [inviteTo]);

	if (!state?.activo) return null;
	const friends = state.amigos
		.filter((a) => a.claveValida)
		.sort(
			(a, b) =>
				Number(b.enLinea) - Number(a.enLinea) || friendName(a).localeCompare(friendName(b), lang),
		);
	if (friends.length === 0) return null;

	return (
		<div className="flex flex-col gap-1.5">
			<span className="text-xs font-medium">{t("Invite friends")}</span>
			<div className="flex flex-col gap-1">
				{friends.map((a) => {
					const done = invited.has(a.clave);
					return (
						<div
							key={a.clave}
							className="flex min-h-9 items-center gap-2 rounded-lg border px-2 py-1"
						>
							<span
								className={cn(
									"size-2 shrink-0 rounded-full",
									a.enLinea ? "bg-emerald-500" : "bg-muted-foreground/40",
								)}
								role="img"
								aria-label={a.enLinea ? t("Online") : t("Offline")}
							/>
							<span className="min-w-0 flex-1 truncate text-xs">{friendName(a)}</span>
							<Button
								size="sm"
								variant={done ? "ghost" : "outline"}
								disabled={sending !== null}
								onClick={() => void invite(a.clave)}
							>
								{sending === a.clave ? (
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
