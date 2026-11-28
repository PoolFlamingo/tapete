import { dialogsState } from "@/lib/open-dialogs";
import { useEditing } from "@/stores/editing-store";
import { useJob } from "@/stores/job-store";
import { useTable } from "@/stores/table-store";
import { useUpdate } from "@/stores/update-store";

/**
 * **Qué impide cerrar la app sin preguntar.** Cada campo es una razón; el
 * diálogo de cierre cuenta solo las que se cumplen.
 */
export type PendingWork = {
	/** La fase del trabajo largo en marcha («Preparando imágenes…»), si lo hay. */
	trabajo: string | null;
	/** Se está bajando o instalando una actualización. */
	actualizando: boolean;
	/** Un diálogo abierto tiene un proceso en curso. */
	dialogoEnCurso: boolean;
	/** Un diálogo abierto tiene algo escrito sin guardar. */
	dialogoSinGuardar: boolean;
	/** La carta que se diseña tiene cambios sin guardar. */
	edicion: boolean;
	/** El deck no se ha podido guardar (se perderían sus últimos cambios). */
	deck: boolean;
	/** Hay una partida abierta en la mesa (se guarda y se puede seguir). */
	partida: boolean;
};

/**
 * Lo que hay pendiente ahora. `deckSinGuardar` lo dice quien intentó guardar
 * el deck antes de cerrar (`guardarAhora`): si no pudo, es una razón más.
 */
export function pendingItems(unsavedDeck = false): PendingWork {
	const dialogs = dialogsState();
	const step = useUpdate.getState().paso;
	return {
		trabajo: useJob.getState().actual?.fase ?? null,
		actualizando: step === "bajando" || step === "instalando",
		dialogoEnCurso: dialogs.enCurso,
		dialogoSinGuardar: dialogs.sinGuardar,
		edicion: useEditing.getState().pendiente !== null,
		deck: unsavedDeck,
		partida: useTable.getState().activa,
	};
}

/** ¿Hay alguna razón para preguntar? */
export function hasPendingWork(p: PendingWork): boolean {
	return (
		p.trabajo !== null ||
		p.actualizando ||
		p.dialogoEnCurso ||
		p.dialogoSinGuardar ||
		p.edicion ||
		p.deck ||
		p.partida
	);
}
