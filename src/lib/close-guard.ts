import { dialogsState } from "@/lib/open-dialogs";
import { useEditing } from "@/stores/editing-store";
import { useJob } from "@/stores/job-store";
import { useTable } from "@/stores/table-store";
import { useUpdate } from "@/stores/update-store";

/**
 * **What prevents closing the app without asking.** Each field is a reason; the close dialog
 * only lists the ones that apply.
 */
export type PendingWork = {
	/** The phase of the long job in progress (“Preparing images…”), if there is one. */
	trabajo: string | null;
	/** An update is downloading or installing. */
	actualizando: boolean;
	/** An open dialog has a process in progress. */
	dialogoEnCurso: boolean;
	/** An open dialog has something typed and unsaved. */
	dialogoSinGuardar: boolean;
	/** The card being designed has unsaved changes. */
	edicion: boolean;
	/** The deck could not be saved (its latest changes would be lost). */
	deck: boolean;
	/** There is a game open on the table (it is saved and can be resumed). */
	partida: boolean;
};

/**
 * What is pending now. `unsavedDeck` is said by whoever tried to save the deck before
 * closing (`saveNow`): if it could not, that is one more reason.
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

/** Is there any reason to ask? */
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
