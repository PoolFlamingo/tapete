import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { ConfirmDialog } from "@/components/confirm";
import { useLang } from "@/components/language-provider";
import { cancelJob } from "@/features/decklist/actions";
import { save as guardarPartida } from "@/features/table/connection";
import { leaveNet } from "@/features/table/net/net-connection";
import { hasPendingWork, type PendingWork, pendingItems } from "@/lib/close-guard";
import { saveNow } from "@/stores/deck-store";
import { useEditing } from "@/stores/editing-store";
import { useNet } from "@/stores/net-store";

/** Guarda lo que quede del deck (el autoguardado espera 800 ms); `false` si no pudo. */
async function saveOpenDeck(): Promise<boolean> {
	try {
		await saveNow();
		return true;
	} catch {
		return false;
	}
}

/**
 * **Cerrar la ventana**: si hay un trabajo largo en marcha, una actualización
 * bajando, algo sin guardar en un diálogo o en la carta que se diseña, se
 * frena el cierre y se pregunta; sin nada de eso, se guarda el deck (por si el
 * último cambio no llegó al autoguardado) y se cierra.
 *
 * Con la carta sin guardar hay una salida más: «Guardar y cerrar».
 *
 * 🛑 Con un escuchante de `onCloseRequested`, Tauri ya no cierra por su
 * cuenta: lo hace `destroy()` (permiso `core:window:allow-destroy` en
 * `capabilities/default.json`; sin él la ventana no se podría cerrar).
 */
export function ConfirmClose() {
	const { t } = useLang();
	const [pending, setPending] = useState<PendingWork | null>(null);
	// El diálogo está abierto: otro intento de cerrar no hace nada más.
	const isOpen = useRef(false);

	useEffect(() => {
		let remove: (() => void) | null = null;
		let alive = true;
		try {
			void getCurrentWindow()
				.onCloseRequested(async (e) => {
					if (isOpen.current) {
						e.preventDefault();
						return;
					}
					const saved = await saveOpenDeck();
					await guardarPartida();
					const p = pendingItems(!saved);
					if (!hasPendingWork(p)) return;
					e.preventDefault();
					isOpen.current = true;
					setPending(p);
				})
				.then((unlisten) => {
					if (alive) remove = unlisten;
					else unlisten();
				})
				.catch(() => {});
		} catch {
			// Fuera de Tauri (la vista en un navegador): no hay ventana que cerrar.
		}
		return () => {
			alive = false;
			remove?.();
		};
	}, []);

	const closeDialog = () => {
		isOpen.current = false;
		setPending(null);
	};

	const close = async () => {
		if (pending?.trabajo != null) cancelJob();
		await saveOpenDeck();
		await guardarPartida();
		// En red, salir con el aviso: el anfitrión cede la partida a otro jugador
		// en vez de desaparecer (y que los demás esperen a notarlo).
		if (useNet.getState().papel) await leaveNet();
		try {
			await getCurrentWindow().destroy();
		} catch {
			toast.error(t("No se ha podido cerrar la ventana."));
		}
	};

	const reasons: string[] = [];
	if (pending?.edicion) reasons.push(t("Hay cambios sin guardar en la carta que estás diseñando."));
	if (pending?.trabajo != null) {
		reasons.push(
			pending.trabajo
				? t("Hay un trabajo en marcha ({fase}).", { fase: pending.trabajo })
				: t("Hay un trabajo en marcha."),
		);
	}
	if (pending?.actualizando) reasons.push(t("Se está descargando o instalando una actualización."));
	if (pending?.dialogoEnCurso) reasons.push(t("Hay un proceso en marcha en una ventana abierta."));
	if (pending?.dialogoSinGuardar)
		reasons.push(t("Hay cambios sin guardar en una ventana abierta."));
	if (pending?.partida)
		reasons.push(t("Hay una partida en la mesa: se guarda y podrás seguirla al volver."));
	if (pending?.deck)
		reasons.push(t("No se ha podido guardar el deck: se perderán sus últimos cambios."));

	return (
		<ConfirmDialog
			abierto={pending !== null}
			onCerrar={closeDialog}
			titulo={t("¿Cerrar Tapete?")}
			descripcion={t("Si cierras ahora, esto se pierde o se interrumpe:")}
			accion={t("Cerrar igualmente")}
			destructiva
			onConfirmar={() => void close()}
			accionAlternativa={
				pending?.edicion
					? {
							texto: t("Guardar y cerrar"),
							onClick: async () => {
								const ok = (await useEditing.getState().pendiente?.guardar()) ?? true;
								if (ok) await close();
								return ok;
							},
						}
					: undefined
			}
		>
			<ul className="list-disc space-y-1 pl-5 text-xs text-muted-foreground">
				{reasons.map((r) => (
					<li key={r}>{r}</li>
				))}
			</ul>
		</ConfirmDialog>
	);
}
