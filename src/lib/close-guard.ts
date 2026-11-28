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
	job: string | null;
	/** An update is downloading or installing. */
	updating: boolean;
	/** An open dialog has a process in progress. */
	dialogInProgress: boolean;
	/** An open dialog has something typed and unsaved. */
	dialogUnsaved: boolean;
	/** The card being designed has unsaved changes. */
	edition: boolean;
	/** The deck could not be saved (its latest changes would be lost). */
	deck: boolean;
	/** There is a game open on the table (it is saved and can be resumed). */
	game: boolean;
};

/**
 * What is pending now. `unsavedDeck` is said by whoever tried to save the deck before
 * closing (`saveNow`): if it could not, that is one more reason.
 */
export function pendingItems(unsavedDeck = false): PendingWork {
	const dialogs = dialogsState();
	const step = useUpdate.getState().step;
	return {
		job: useJob.getState().current?.phase ?? null,
		updating: step === "downloading" || step === "installing",
		dialogInProgress: dialogs.inProgress,
		dialogUnsaved: dialogs.unsaved,
		edition: useEditing.getState().pending !== null,
		deck: unsavedDeck,
		game: useTable.getState().isActive,
	};
}

/** Is there any reason to ask? */
export function hasPendingWork(p: PendingWork): boolean {
	return (
		p.job !== null ||
		p.updating ||
		p.dialogInProgress ||
		p.dialogUnsaved ||
		p.edition ||
		p.deck ||
		p.game
	);
}
