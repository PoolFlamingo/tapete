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
 * **Library**: the decks saved on this device, with tags, favorites, search, filters, sorting,
 * groups and two views (grid and list). Open, rename, duplicate, delete (one or several), take a
 * deck away with its images (`.pbdeck`) and free the space of the images nobody uses any more.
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

	// Whatever no longer exists is removed from the selection.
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
		const d = await call("deck_create", { name: t("Untitled deck") });
		// If a tag is being viewed, the new deck is born with it.
		if (filters.etiquetas.length === 1)
			await call("deck_tags_set", { decks: [d.id], add: filters.etiquetas, remove: [] });
		await openDeck(d.id);
		useUi.getState().setVista("deck");
	});

	const duplicate = guarded(async (d: DeckSummary) => {
		await saveNow();
		await call("deck_duplicate", { id: d.id, name: t("{n} (copy)", { n: deckName(d.name) }) });
		await reload();
	});

	const exportPackage = guarded(async (d: DeckSummary) => {
		await saveNow();
		const destination = await saveForExport(
			{
				title: t("Export deck with its images"),
				filters: [{ name: "Tapete", extensions: ["pbdeck"] }],
			},
			safeName(d.name, "pbdeck"),
		);
		if (!destination) return;
		const bytes = await call("deck_export_package", { id: d.id, path: destination });
		toast.success(t("Deck exported ({mb})", { mb: megabytes(bytes) }), {
			// On mobile there is no folder to show (it is a `content://`): it is shared.
			action: (await isMobile())
				? {
						label: t("Share"),
						onClick: () => void call("file_share", { path: destination }),
					}
				: {
						label: t("Show in folder"),
						onClick: () => void call("export_reveal", { path: destination }),
					},
		});
	});

	const importPackage = guarded(async () => {
		const path = (
			await openForImport({
				title: t("Import deck"),
				multiple: false,
				directory: false,
				filters: [{ name: "Tapete", extensions: ["pbdeck"] }],
			})
		)?.[0];
		if (!path) return;
		// Shows what it brings and asks (with proxies or originals only, and whether you already have
		// it): the same dialog as when receiving from another device.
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
				// With something selected, pressing keeps selecting (open: double click or the menu).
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
		// With a finger: long-pressing a deck enters selection mode with it selected; afterwards taps
		// add or remove (`pulsar`, with something selected).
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

	// Keyboard: Ctrl+F searches, Ctrl+A selects everything visible, Esc releases, Del deletes.
	useEffect(() => {
		const onKey = (e: KeyboardEvent) => {
			// Android's “back” sends an Escape to the `document` (`lib/back.ts`): it is not an element.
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
						titulo={t("Library")}
						acciones={
							mobile ? (
								<Button size="sm" onClick={next}>
									<Icon icon="lucide:plus" />
									{t("New deck")}
								</Button>
							) : (
								<>
									<Button size="sm" variant="ghost" onClick={openFreeSpace}>
										<Icon icon="lucide:hard-drive-download" />
										{t("Free up space")}
									</Button>
									<Button size="sm" variant="outline" onClick={importPackage}>
										<Icon icon="lucide:import" />
										{t("Import .pbdeck")}
									</Button>
									<Button size="sm" onClick={next}>
										<Icon icon="lucide:plus" />
										{t("New deck")}
									</Button>
								</>
							)
						}
						menu={
							<>
								<MenuRow
									icono="lucide:import"
									texto={t("Import .pbdeck")}
									onClick={importPackage}
								/>
								<MenuRow
									icono="lucide:hard-drive-download"
									texto={t("Free up space")}
									onClick={openFreeSpace}
								/>
							</>
						}
					/>
					<div className="flex min-h-0 flex-1">
						{/* Mobile: the sidebar is a sheet (opened with “Tags”). */}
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
							const d = await call("deck_create", { name: t("Untitled deck") });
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

/** The strip at the top when there are selected decks. */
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
	const favoriteLabel = allFavorites ? t("Remove from favourites") : t("Add to favourites");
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
						? t("1 deck selected")
						: t("{n} decks selected", { n: selection.length })}
				</span>
				{missing && (
					<Button
						size="xs"
						variant="ghost"
						className={cn(mobile && "ml-auto")}
						onClick={onSelectAll}
					>
						{t("Select all##choose")}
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
						<Button size={mobile ? "icon-xs" : "xs"} variant="outline" aria-label={t("Actions")}>
							<Icon icon="lucide:more-horizontal" />
							{!mobile && t("Actions")}
						</Button>
					</DeckMenuButton>
				)}
				<Button
					size={mobile ? "icon-xs" : "xs"}
					variant="ghost"
					className="text-destructive"
					aria-label={t("Delete")}
					onClick={onRemove}
				>
					<Icon icon="lucide:trash-2" />
					{!mobile && t("Delete")}
				</Button>
				<Button size="icon-xs" variant="ghost" onClick={onClear} aria-label={t("Clear selection")}>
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
					? t("Delete “{n}”?", { n: deckName(only.name) })
					: t("Delete {n} decks?", { n: ids?.length ?? 0 })
			}
			descripcion={
				only
					? t("The deck is removed from the library. This can't be undone.")
					: t("The decks are removed from the library. This can't be undone.")
			}
			accion={t("Delete")}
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
					<DialogTitle>{t("Rename deck")}</DialogTitle>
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
						{t("Cancel")}
					</Button>
					<Button size="sm" onClick={done} disabled={!name.trim()}>
						{t("Save")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
