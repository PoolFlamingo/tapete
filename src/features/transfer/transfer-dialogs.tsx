import { ImportDialog } from "./import-dialog";
import { ShareDialog } from "./share-dialog";
import { TransferDialog } from "./transfer-dialog";

/** Los diálogos de pasar decks, montados una vez en el marco de la app. */
export function TransferDialogs() {
	return (
		<>
			<TransferDialog />
			<ShareDialog />
			<ImportDialog />
		</>
	);
}
