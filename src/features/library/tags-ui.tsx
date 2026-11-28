import { type ReactNode, useState } from "react";
import { toast } from "sonner";
import type { Tag } from "@/bindings/Tag";
import { ConfirmDialog } from "@/components/confirm";
import { useLang } from "@/components/language-provider";
import { LIBRARY_ORGANIZER, PLAY_ORGANIZER } from "./preferences";
import { useLibrary } from "./store";
import { TagDialog, type TagEditing } from "./tag-dialog";

/**
 * El crear, editar y borrar etiquetas de la barra lateral y del menú de los
 * decks: el estado de sus diálogos y los diálogos (`dialogos`, que la pantalla
 * pone en su árbol).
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
				titulo={t("¿Eliminar la etiqueta «{n}»?", { n: toDelete?.name ?? "" })}
				descripcion={t("Se quita de los decks que la llevan; los decks no se borran.")}
				accion={t("Eliminar")}
				destructiva
				onConfirmar={() => {
					if (!toDelete) return;
					const id = toDelete.id;
					useLibrary
						.getState()
						.borrarEtiqueta(id)
						.then(() => {
							// Fuera de los filtros de las dos pantallas, que ya no existe.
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
