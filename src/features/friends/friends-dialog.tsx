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
 * **Amigos** (plan Tapete, Fase D): sin aceptar, la pantalla del consentimiento (D0); después, la
 * lista (mi código, añadir, solicitudes, amigos) o la conversación con uno. A pantalla completa en
 * el móvil.
 */
export function FriendsDialog() {
	const { t, mensaje: message } = useLang();
	const isOpen = useFriends((s) => s.abierto);
	const chat = useFriends((s) => s.chat);
	const state = useFriends((s) => s.estado);
	const friend = chat ? (state?.amigos.find((a) => a.clave === chat) ?? null) : null;
	const active = state?.activo ?? false;
	const onError = useCallback((e: unknown) => toast.error(message(e)), [message]);
	const onNotice = useCallback((text: string) => toast.success(text), []);

	// Al abrir: ponerse al día (lo que llegó mientras no se miraba).
	useEffect(() => {
		if (isOpen && active) void call("friends_sync").catch(() => {});
	}, [isOpen, active]);

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useFriends.getState().cerrar()}>
			<AdaptiveDialog
				// Sin aceptar, a la medida del texto; la lista y el chat, con alto fijo (no salta al
				// cambiar de una a otro).
				className={cn(
					"flex flex-col sm:max-w-lg",
					active ? "h-[min(42rem,88dvh)]" : "max-h-[88dvh]",
				)}
				cambiosSinGuardar={false}
			>
				{/* De lado y con el teclado solo quedan ~150 dp: lo que queda es para el chat. */}
				<DialogHeader className="landscape:[[data-formato=movil][data-teclado]_&]:hidden">
					<DialogTitle className="flex items-center gap-1.5">
						<Icon icon="lucide:users" className="size-4 text-primary" />
						{t("Amigos")}
					</DialogTitle>
					<DialogDescription className={active ? "sr-only" : undefined}>
						{t("Amigos, mensajes cifrados e invitaciones a partidas.")}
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
							{t("Reintentar")}
						</Button>
					</div>
				)}
				{!state || !active ? (
					<Consent onError={onError} />
				) : friend ? (
					<Conversation key={friend.clave} amigo={friend} onError={onError} />
				) : (
					<FriendList estado={state} onError={onError} onAviso={onNotice} />
				)}
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * Pasa a Rust los textos de los avisos del sistema, ya traducidos (Rust no escribe prosa), al
 * arrancar y al cambiar de idioma.
 */
export function FriendNoticeTexts() {
	const { t } = useLang();
	useEffect(() => {
		void call("friends_texts", {
			texts: {
				titulo: "Tapete",
				mensajeDe: t("Mensaje de {apodo}", { apodo: "{apodo}" }),
				invitacionDe: t("{apodo} te invita a una partida", { apodo: "{apodo}" }),
			},
		}).catch(() => {});
	}, [t]);
	return null;
}
