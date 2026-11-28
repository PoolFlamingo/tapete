/**
 * Dialogs with sections (Settings, Statistics) on a phone are a list that enters each
 * section. Android's “back”, with a section open, has to return to the list and not close the
 * dialog.
 *
 * 🛑 Why it is not a `registerBack` (`lib/back.ts`): with a dialog open, `goBack()` closes the
 * top Radix layer by sending an `Escape` and never reaches the registered handlers. The
 * `Escape` does go through the `DialogContent`'s `onEscapeKeyDown`, which is where it is
 * intercepted.
 */
export function backOnEscape(
	inSection: boolean,
	goBack: () => void,
): (e: { preventDefault: () => void }) => void {
	return (e) => {
		if (!inSection) return;
		e.preventDefault();
		goBack();
	};
}
