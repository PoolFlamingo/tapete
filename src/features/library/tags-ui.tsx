import { type ReactNode, useState } from "react";
import { toast } from "sonner";
import type { Tag } from "@/bindings/Tag";
import { ConfirmDialog } from "@/components/confirm";
import { useLang } from "@/components/language-provider";
import { LIBRARY_ORGANIZER, PLAY_ORGANIZER } from "./preferences";
import { useLibrary } from "./store";
import { TagDialog, type TagEditing } from "./tag-dialog";

/**
 * Creating, editing and deleting tags from the sidebar and the deck menu: the state of their
 * dialogs and the dialogs (`dialogos`, which the screen puts in its tree).
 */
export function useTagsUi(): {
	edit: (e: TagEditing) => void;
	remove: (t: Tag) => void;
	dialogs: ReactNode;
} {
	const { t, message } = useLang();
	const [editing, setEditing] = useState<TagEditing | null>(null);
	const [toDelete, setToDelete] = useState<Tag | null>(null);
	const dialogs = (
		<>
			<TagDialog editing={editing} onClose={() => setEditing(null)} />
			<ConfirmDialog
				isOpen={toDelete !== null}
				onClose={() => setToDelete(null)}
				title={t("Delete the tag “{n}”?", { n: toDelete?.name ?? "" })}
				description={t("It's removed from the decks that have it; the decks aren't deleted.")}
				action={t("Delete")}
				destructive
				onConfirm={() => {
					if (!toDelete) return;
					const id = toDelete.id;
					useLibrary
						.getState()
						.removeTag(id)
						.then(() => {
							// Removed from the filters of both screens, since it no longer exists.
							for (const o of [LIBRARY_ORGANIZER, PLAY_ORGANIZER]) {
								const f = o.filters.getState();
								if (f.filters.tags.includes(id))
									f.setFilters({ tags: f.filters.tags.filter((x) => x !== id) });
							}
						})
						.catch((e) => toast.error(message(e)));
				}}
			/>
		</>
	);
	return { edit: setEditing, remove: setToDelete, dialogs: dialogs };
}
