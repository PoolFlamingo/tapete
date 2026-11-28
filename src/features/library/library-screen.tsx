import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { DeckSummary } from "@/bindings/DeckSummary";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuRow } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { Dialog, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { megabytes, safeName } from "@/features/export/actions";
import { useTransferUi } from "@/features/transfer/store";
import { openForImport, saveForExport } from "@/lib/dialogs";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { isMobile } from "@/lib/platform";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { openDeck, saveNow, useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { type Actions, DeckActionsContext, DeckMenuButton } from "./deck-menu";
import { DecksArea, useOrganized } from "./decks-area";
import { FreeSpaceDialog } from "./free-space-dialog";
import { type DeckSelection, DeckSelectionContext } from "./grid-view";
import { clickIntent, enterSelection, updateSelection } from "./organize";
import { useFilters, usePrefs } from "./preferences";
import { PropertiesDialog } from "./properties-dialog";
import { Sidebar } from "./sidebar";
import { useLibrary } from "./store";
import { useTagsUi } from "./tags-ui";
import { Toolbar } from "./toolbar";

/**
 * **Biblioteca**: los decks guardados en este equipo, con etiquetas,
 * favoritos, búsqueda, filtros, orden, grupos y dos vistas (cuadrícula y
 * lista). Abrir, renombrar, duplicar, borrar (uno o varios), llevarse un deck
 * con sus imágenes (`.pbdeck`) y liberar el espacio de las imágenes que ya no
 * usa nadie.
 */
export function LibraryScreen() {
	const { t, mensaje: message } = useLang();
	const mobile = useFormFactor().tamano === "movil";
	const current = useDeck((s) => s.deck?.id ?? null);
	const decks = useLibrary((s) => s.decks);
	const prefs = usePrefs();
	const { filtros: filters, ponerFiltros: updateFilters } = useFilters();
	const organized = useOrganized();
	const { enPantalla: onScreen } = organized;
	const tagsUi = useTagsUi();
	const deckName = useDeckName();

	const [selection, setSelection] = useState<string[]>([]);
	const anchor = useRef<string | null>(null);
	const [rename, setRename] = useState<DeckSummary | null>(null);
	const [remove, setToRemove] = useState<string[] | null>(null);
	const [propertiesId, setPropertiesId] = useState<string | null>(null);
	const [freeing, setFreeing] = useState(false);
	const searchRef = useRef<HTMLInputElement>(null);

	const guarded = useCallback(
		<A extends unknown[]>(f: (...a: A) => Promise<unknown>) =>
			(...a: A) => {
				f(...a).catch((e) => toast.error(message(e)));
			},
		[message],
	);

	useEffect(() => {
		useLibrary
			.getState()
			.cargar()
			.catch((e) => toast.error(message(e)));
	}, [message]);

	// Fuera de la selección lo que ya no existe.
	useEffect(() => {
		if (!decks) return;
		const existingIds = new Set(decks.map((d) => d.id));
		setSelection((s) =>
			s.every((id) => existingIds.has(id)) ? s : s.filter((id) => existingIds.has(id)),
		);
	}, [decks]);

	const refresh = () => useLibrary.getState().refrescar();
	const reload = () => useLibrary.getState().cargar();

	const open = guarded(async (id: string) => {
		await openDeck(id);
		useUi.getState().setVista("deck");
	});

	const next = guarded(async () => {
		await saveNow();
		const d = await call("deck_create", { name: t("Deck sin título") });
		// Si se está mirando una etiqueta, el deck nuevo nace con ella.
		if (filters.etiquetas.length === 1)
			await call("deck_tags_set", { decks: [d.id], add: filters.etiquetas, remove: [] });
		await openDeck(d.id);
		useUi.getState().setVista("deck");
	});

	const duplicate = guarded(async (d: DeckSummary) => {
		await saveNow();
		await call("deck_duplicate", { id: d.id, name: t("{n} (copia)", { n: deckName(d.name) }) });
		await reload();
	});

	const exportPackage = guarded(async (d: DeckSummary) => {
		await saveNow();
		const destination = await saveForExport(
			{
				title: t("Exportar deck con sus imágenes"),
				filters: [{ name: "Tapete", extensions: ["pbdeck"] }],
			},
			safeName(d.name, "pbdeck"),
		);
		if (!destination) return;
		const bytes = await call("deck_export_package", { id: d.id, path: destination });
		toast.success(t("Deck exportado ({mb})", { mb: megabytes(bytes) }), {
			// En móvil no hay carpeta que enseñar (es un `content://`): se comparte.
			action: (await isMobile())
				? {
						label: t("Compartir"),
						onClick: () => void call("file_share", { path: destination }),
					}
				: {
						label: t("Mostrar en carpeta"),
						onClick: () => void call("export_reveal", { path: destination }),
					},
		});
	});

	const importPackage = guarded(async () => {
		const path = (
			await openForImport({
				title: t("Importar deck"),
				multiple: false,
				directory: false,
				filters: [{ name: "Tapete", extensions: ["pbdeck"] }],
			})
		)?.[0];
		if (!path) return;
		// Enseña lo que trae y pregunta (con proxies o solo originales, y si ya
		// lo tienes): el mismo diálogo que al recibir de otro equipo.
		useTransferUi.getState().abrirImportar(path);
	});

	const openFreeSpace = () => setFreeing(true);

	const actions: Actions = {
		abrir: open,
		propiedades: setPropertiesId,
		renombrar: setRename,
		duplicar: duplicate,
		exportar: exportPackage,
		borrar: setToRemove,
		nuevaEtiqueta: (ids) => tagsUi.editar({ tipo: "nueva", para: ids }),
		seleccion: selection,
	};

	const sel: DeckSelection = {
		seleccion: selection,
		casillas: true,
		abierto: current,
		pulsar: (id, e) => {
			const what = clickIntent(selection.length, e);
			if (what === "tramo") {
				setSelection((s) => updateSelection(s, onScreen, id, anchor.current, "tramo"));
			} else if (what === "alternar") {
				// Con algo elegido, pulsar sigue eligiendo (abrir: doble clic o el menú).
				setSelection((s) => updateSelection(s, onScreen, id, null, "alternar"));
				anchor.current = id;
			} else {
				open(id);
			}
		},
		alternar: (id, e) => {
			if (e?.shiftKey) {
				setSelection((s) => updateSelection(s, onScreen, id, anchor.current, "tramo"));
				return;
			}
			setSelection((s) => updateSelection(s, onScreen, id, null, "alternar"));
			anchor.current = id;
		},
		// Con el dedo: mantener pulsado un deck entra en el modo selección con él
		// elegido; después los toques suman o quitan (`pulsar`, con algo elegido).
		entrarSeleccion: (id) => {
			setSelection((s) => enterSelection(s, id));
			anchor.current = id;
		},
		marcar: (ids, enabled) =>
			setSelection((s) =>
				enabled ? [...new Set([...s, ...ids])] : s.filter((x) => !ids.includes(x)),
			),
		abrir: open,
	};

	// Teclado: Ctrl+F busca, Ctrl+A elige todo lo visible, Esc suelta, Supr borra.
	useEffect(() => {
		const onKey = (e: KeyboardEvent) => {
			// El «atrás» de Android manda un Escape al `document` (`lib/atras.ts`): no es un elemento.
			const el = e.target instanceof Element ? e.target : null;
			if (el?.closest('[role="dialog"],[role="menu"],[role="alertdialog"]')) return;
			const typing = !!el?.closest("input,textarea,[contenteditable=true]");
			const ctrl = e.ctrlKey || e.metaKey;
			if (ctrl && e.key.toLowerCase() === "f") {
				e.preventDefault();
				searchRef.current?.focus();
				searchRef.current?.select();
			} else if (typing) {
				if (e.key === "Escape" && el === searchRef.current && filters.texto) {
					updateFilters({ texto: "" });
				}
			} else if (ctrl && e.key.toLowerCase() === "a") {
				e.preventDefault();
				setSelection(onScreen);
			} else if (e.key === "Escape" && selection.length > 0) {
				setSelection([]);
			} else if ((e.key === "Delete" || e.key === "Supr") && selection.length > 0) {
				setToRemove(selection);
			}
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [onScreen, selection, filters.texto, updateFilters]);

	return (
		<DeckActionsContext.Provider value={actions}>
			<DeckSelectionContext.Provider value={sel}>
				<section className="flex h-full min-h-0 flex-col">
					<Toolbar
						ref={searchRef}
						titulo={t("Biblioteca")}
						acciones={
							mobile ? (
								<Button size="sm" onClick={next}>
									<Icon icon="lucide:plus" />
									{t("Nuevo deck")}
								</Button>
							) : (
								<>
									<Button size="sm" variant="ghost" onClick={openFreeSpace}>
										<Icon icon="lucide:hard-drive-download" />
										{t("Liberar espacio")}
									</Button>
									<Button size="sm" variant="outline" onClick={importPackage}>
										<Icon icon="lucide:import" />
										{t("Importar .pbdeck")}
									</Button>
									<Button size="sm" onClick={next}>
										<Icon icon="lucide:plus" />
										{t("Nuevo deck")}
									</Button>
								</>
							)
						}
						menu={
							<>
								<MenuRow
									icono="lucide:import"
									texto={t("Importar .pbdeck")}
									onClick={importPackage}
								/>
								<MenuRow
									icono="lucide:hard-drive-download"
									texto={t("Liberar espacio")}
									onClick={openFreeSpace}
								/>
							</>
						}
					/>
					<div className="flex min-h-0 flex-1">
						{/* Móvil: la barra lateral es una hoja (se abre con «Etiquetas»). */}
						{(prefs.lateral || mobile) && (
							<Sidebar
								onNuevaEtiqueta={() => tagsUi.editar({ tipo: "nueva", para: selection })}
								onEditarEtiqueta={(tag) => tagsUi.editar({ tipo: "editar", tag })}
								onBorrarEtiqueta={tagsUi.borrar}
							/>
						)}
						<DecksArea
							org={organized}
							flotante={
								selection.length > 0 && (
									<SelectionBar
										seleccion={selection}
										visibles={onScreen}
										onTodos={() => setSelection(onScreen)}
										onSoltar={() => setSelection([])}
										onBorrar={() => setToRemove(selection)}
									/>
								)
							}
						/>
					</div>
				</section>

				<RenameDialog
					deck={rename}
					onCerrar={() => setRename(null)}
					onHecho={guarded(async (id: string, name: string) => {
						await call("deck_rename", { id, name: name });
						if (id === useDeck.getState().deck?.id)
							useDeck.getState().setSinHistorial({ name: name });
						await refresh();
					})}
				/>
				<FreeSpaceDialog abierto={freeing} onCerrar={() => setFreeing(false)} />
				<PropertiesDialog
					id={propertiesId}
					onCerrar={() => setPropertiesId(null)}
					onNuevaEtiqueta={(deckIds) => tagsUi.editar({ tipo: "nueva", para: deckIds })}
				/>
				{tagsUi.dialogos}
				<ConfirmDelete
					ids={remove}
					onCerrar={() => setToRemove(null)}
					onConfirmar={guarded(async () => {
						if (!remove) return;
						const isOpen = useDeck.getState().deck?.id;
						for (const id of remove) await call("deck_delete", { id });
						if (isOpen && remove.includes(isOpen)) {
							const d = await call("deck_create", { name: t("Deck sin título") });
							await openDeck(d.id);
						}
						setSelection((s) => s.filter((x) => !remove.includes(x)));
						await reload();
					})}
				/>
			</DeckSelectionContext.Provider>
		</DeckActionsContext.Provider>
	);
}

/** La franja de arriba cuando hay decks elegidos. */
function SelectionBar({
	seleccion: selection,
	visibles: visibleList,
	onTodos: onSelectAll,
	onSoltar: onClear,
	onBorrar: onRemove,
}: {
	seleccion: string[];
	visibles: string[];
	onTodos: () => void;
	onSoltar: () => void;
	onBorrar: () => void;
}) {
	const { t } = useLang();
	const decks = useLibrary((s) => s.decks) ?? [];
	const chosen = decks.filter((d) => selection.includes(d.id));
	const first = chosen[0];
	const allFavorites = chosen.length > 0 && chosen.every((d) => d.pinned);
	const missing = visibleList.some((id) => !selection.includes(id));
	const mobile = useFormFactor().tamano === "movil";
	const favoriteLabel = allFavorites ? t("Quitar de favoritos") : t("Añadir a favoritos");
	return (
		<div
			className={cn(
				"absolute z-10 flex rounded-xl border bg-popover text-xs shadow-lg",
				mobile
					? "inset-x-2 bottom-9 flex-col gap-1 p-1.5 pl-3"
					: "bottom-9 left-1/2 -translate-x-1/2 items-center gap-1.5 py-1.5 pr-1.5 pl-3 whitespace-nowrap",
			)}
		>
			<div className="flex items-center gap-1.5">
				<span className="font-medium">
					{selection.length === 1
						? t("1 deck elegido")
						: t("{n} decks elegidos", { n: selection.length })}
				</span>
				{missing && (
					<Button
						size="xs"
						variant="ghost"
						className={cn(mobile && "ml-auto")}
						onClick={onSelectAll}
					>
						{t("Elegir todos")}
					</Button>
				)}
			</div>
			<div className={cn("flex items-center gap-1.5", mobile ? "justify-around" : "ml-2")}>
				<Button
					size={mobile ? "icon-xs" : "xs"}
					variant="ghost"
					aria-label={favoriteLabel}
					onClick={() => void useLibrary.getState().favorito(selection, !allFavorites)}
				>
					<Icon
						icon="lucide:star"
						className={cn(allFavorites && "fill-amber-400 text-amber-500")}
					/>
					{!mobile && favoriteLabel}
				</Button>
				{first && (
					<DeckMenuButton deck={first}>
						<Button size={mobile ? "icon-xs" : "xs"} variant="outline" aria-label={t("Acciones")}>
							<Icon icon="lucide:more-horizontal" />
							{!mobile && t("Acciones")}
						</Button>
					</DeckMenuButton>
				)}
				<Button
					size={mobile ? "icon-xs" : "xs"}
					variant="ghost"
					className="text-destructive"
					aria-label={t("Eliminar")}
					onClick={onRemove}
				>
					<Icon icon="lucide:trash-2" />
					{!mobile && t("Eliminar")}
				</Button>
				<Button
					size="icon-xs"
					variant="ghost"
					onClick={onClear}
					aria-label={t("Soltar la selección")}
				>
					<Icon icon="lucide:x" />
				</Button>
			</div>
		</div>
	);
}

function ConfirmDelete({
	ids,
	onCerrar: onClose,
	onConfirmar: onConfirm,
}: {
	ids: string[] | null;
	onCerrar: () => void;
	onConfirmar: () => void;
}) {
	const { t } = useLang();
	const decks = useLibrary((s) => s.decks) ?? [];
	const deckName = useDeckName();
	const only = ids?.length === 1 ? decks.find((d) => d.id === ids[0]) : undefined;
	return (
		<ConfirmDialog
			abierto={ids !== null}
			onCerrar={onClose}
			titulo={
				only
					? t("¿Eliminar «{n}»?", { n: deckName(only.name) })
					: t("¿Eliminar {n} decks?", { n: ids?.length ?? 0 })
			}
			descripcion={
				only
					? t("El deck se borra de la biblioteca. Esto no se puede deshacer.")
					: t("Los decks se borran de la biblioteca. Esto no se puede deshacer.")
			}
			accion={t("Eliminar")}
			destructiva
			onConfirmar={onConfirm}
		/>
	);
}

function RenameDialog({
	deck,
	onCerrar: onClose,
	onHecho: onDone,
}: {
	deck: DeckSummary | null;
	onCerrar: () => void;
	onHecho: (id: string, name: string) => void;
}) {
	const { t } = useLang();
	const deckName = useDeckName();
	const [name, setName] = useState("");
	useEffect(() => setName(deckName(deck?.name ?? "")), [deck, deckName]);
	const done = () => {
		if (!deck || !name.trim()) return;
		onDone(deck.id, name.trim());
		onClose();
	};
	return (
		<Dialog open={deck !== null} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog compacto className="sm:max-w-sm" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Renombrar deck")}</DialogTitle>
				</DialogHeader>
				<Input
					autoFocus
					value={name}
					onChange={(e) => setName(e.target.value)}
					onKeyDown={(e) => e.key === "Enter" && done()}
					className="text-sm"
				/>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cancelar")}
					</Button>
					<Button size="sm" onClick={done} disabled={!name.trim()}>
						{t("Guardar")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
