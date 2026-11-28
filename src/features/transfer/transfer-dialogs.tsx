import { ImportDialog } from "./import-dialog";
import { ShareDialog } from "./share-dialog";
import { TransferDialog } from "./transfer-dialog";

/** The deck transfer dialogs, mounted once in the app frame. */
export function TransferDialogs() {
	return (
		<>
			<TransferDialog />
			<ShareDialog />
			<ImportDialog />
		</>
	);
}
