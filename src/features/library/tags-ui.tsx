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
	editar: (e: TagEditing) => void;
	borrar: (t: Tag) => void;
	dialogos: ReactNode;
} {
	const { t, mensaje: message } = useLang();
	const [editing, setEditing] = useState<TagEditing | null>(null);
	const [toDelete, setToDelete] = useState<Tag | null>(null);
	const dialogs = (
		<>
			<TagDialog editando={editing} onCerrar={() => setEditing(null)} />
			<ConfirmDialog
				abierto={toDelete !== null}
				onCerrar={() => setToDelete(null)}
				titulo={t("Delete the tag “{n}”?", { n: toDelete?.name ?? "" })}
				descripcion={t("It's removed from the decks that have it; the decks aren't deleted.")}
				accion={t("Delete")}
				destructiva
				onConfirmar={() => {
					if (!toDelete) return;
					const id = toDelete.id;
					useLibrary
						.getState()
						.borrarEtiqueta(id)
						.then(() => {
							// Removed from the filters of both screens, since it no longer exists.
							for (const o of [LIBRARY_ORGANIZER, PLAY_ORGANIZER]) {
								const f = o.filtros.getState();
								if (f.filtros.etiquetas.includes(id))
									f.ponerFiltros({ etiquetas: f.filtros.etiquetas.filter((x) => x !== id) });
							}
						})
						.catch((e) => toast.error(message(e)));
				}}
			/>
		</>
	);
	return { editar: setEditing, borrar: setToDelete, dialogos: dialogs };
}
