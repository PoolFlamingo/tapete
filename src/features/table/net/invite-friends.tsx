import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { friendName, useFriends } from "@/stores/friends-store";

/**
 * **Invitar amigos a la partida** desde la sala de espera, como en Steam: cada amigo con su botón,
 * los conectados primero. La invitación es un mensaje cifrado con el código sin IP
 * (`friends_invite`, `red::codigo::solo_rele`); el amigo pulsa «Unirse» y entra con su deck.
 * Si se llegó aquí con «Invitar a una partida» desde Amigos (`invitarA`), esa invitación sale sola.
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

	// La que se pidió desde Amigos, en cuanto hay código. Se lee y se vacía del store a la vez (no de
	// lo que vio este render): un efecto que corre dos veces no la manda dos veces.
	useEffect(() => {
		const key = useFriends.getState().invitarA;
		if (!key) return;
		useFriends.getState().pedirInvitar(null);
		void invite(key);
		// biome-ignore lint/correctness/useExhaustiveDependencies: una vez por petición.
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
			<span className="text-xs font-medium">{t("Invitar amigos")}</span>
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
								aria-label={a.enLinea ? t("Conectado") : t("Desconectado")}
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
								{done ? t("Invitado") : t("Invitar")}
							</Button>
						</div>
					);
				})}
			</div>
		</div>
	);
}
