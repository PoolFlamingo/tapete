import { useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { DialogFooter } from "@/components/ui/dialog";
import { call } from "@/lib/ipc";
import { useFriends } from "@/stores/friends-store";

/**
 * **Antes de nada, el consentimiento** (plan D0): la app no habla con el servidor de Tapete hasta
 * que la persona lee qué se manda y acepta. Sin aceptar, todo lo demás de la app sigue igual.
 */
export function Consent({ onError }: { onError: (e: unknown) => void }) {
	const { t } = useLang();
	const [busy, setBusy] = useState(false);
	const accept = async () => {
		setBusy(true);
		try {
			useFriends.getState().poner(await call("friends_enable"));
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
					"Para tener amigos, escribiros y mandaros invitaciones, la app usa el servidor de Tapete. La partida sigue yendo de un equipo a otro, sin pasar por él.",
				)}
			</p>
			<div className="grid gap-2.5 sm:grid-cols-2">
				<div className="flex flex-col gap-1.5 rounded-lg border p-2.5">
					<span className="flex items-center gap-1.5 font-medium">
						<Icon icon="lucide:upload" className="size-4 text-primary" />
						{t("Se manda")}
					</span>
					<ul className="list-disc space-y-1 pl-4 text-muted-foreground">
						<li>{t("Tu apodo (el de jugar en red) y la clave pública de este equipo.")}</li>
						<li>{t("La plataforma y la versión de la app.")}</li>
						<li>{t("Con quién eres amigo y cuándo se te vio conectado.")}</li>
						<li>{t("Tus mensajes, cifrados: el servidor no puede leerlos.")}</li>
					</ul>
				</div>
				<div className="flex flex-col gap-1.5 rounded-lg border p-2.5">
					<span className="flex items-center gap-1.5 font-medium">
						<Icon icon="lucide:shield-check" className="size-4 text-primary" />
						{t("No se manda")}
					</span>
					<ul className="list-disc space-y-1 pl-4 text-muted-foreground">
						<li>{t("El texto de tus mensajes ni las invitaciones.")}</li>
						<li>{t("Tus decks, tus cartas ni tus partidas.")}</li>
						<li>{t("Tu nombre real, tu correo ni tus contactos.")}</li>
					</ul>
				</div>
			</div>
			<p className="text-muted-foreground">
				{t(
					"Los mensajes que nadie recoge se borran a los 30 días. Puedes dejarlo cuando quieras en este mismo diálogo y pedir que se borre todo del servidor.",
				)}
			</p>
			<DialogFooter className="items-center gap-2 sm:justify-between">
				<Button variant="link" size="sm" onClick={() => void call("friends_privacy")}>
					<Icon icon="lucide:external-link" className="size-4" />
					{t("Política de privacidad")}
				</Button>
				<Button size="sm" onClick={() => void accept()} disabled={busy}>
					{busy && <Icon icon="lucide:loader-2" className="size-4 animate-spin" />}
					{t("Aceptar y entrar")}
				</Button>
			</DialogFooter>
		</div>
	);
}
