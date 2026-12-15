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
import { WithHelp } from "@/components/with-help";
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
import { useSampleDecks } from "./sample-store";
import { Sidebar } from "./sidebar";
import { useLibrary } from "./store";
import { useTagsUi } from "./tags-ui";
import { Toolbar } from "./toolbar";

/**
 * **Library**: the decks saved on this device, with tags, favorites, search, filters, sorting,
 * groups and two views (grid and list). Open, rename, duplicate, delete (one or several), take a
 * deck away with its images (`.tapdeck`) and free the space of the images nobody uses any more.
 */
export function LibraryScreen() {
	const { t, message } = useLang();
	const mobile = useFormFactor().size === "phone";
	const current = useDeck((s) => s.deck?.id ?? null);
	const decks = useLibrary((s) => s.decks);
	const prefs = usePrefs();
	const { filters, setFilters: updateFilters } = useFilters();
	const organized = useOrganized();
	const { onScreen } = organized;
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
			.load()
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

	const refresh = () => useLibrary.getState().refresh();
	const reload = () => useLibrary.getState().load();

	const open = guarded(async (id: string) => {
		await openDeck(id);
		useUi.getState().setView("deck");
	});

	// "New deck" first asks for the name (Pablo, 2026-12-06); the deck is created on accepting.
	const [creating, setCreating] = useState(false);
	const next = () => setCreating(true);
	const create = guarded(async (name: string) => {
		await saveNow();
		const d = await call("deck_create", { name: name });
		// If a tag is being viewed, the new deck is born with it.
		if (filters.tags.length === 1)
			await call("deck_tags_set", { decks: [d.id], add: filters.tags, remove: [] });
		await openDeck(d.id);
		useUi.getState().setView("deck");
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
				filters: [{ name: "Tapete", extensions: ["tapdeck"] }],
			},
			safeName(d.name, "tapdeck"),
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
				filters: [{ name: "Tapete", extensions: ["tapdeck", "pbdeck"] }],
			})
		)?.[0];
		if (!path) return;
		// Shows what it brings and asks (with proxies or originals only, and whether you already have
		// it): the same dialog as when receiving from another device.
		useTransferUi.getState().openImport(path);
	});

	const openFreeSpace = () => setFreeing(true);

	const actions: Actions = {
		open: open,
		properties: setPropertiesId,
		rename: setRename,
		duplicate: duplicate,
		exportDeck: exportPackage,
		remove: setToRemove,
		newTag: (ids) => tagsUi.edit({ kind: "new", to: ids }),
		selection: selection,
	};

	const sel: DeckSelection = {
		selection: selection,
		checkboxes: true,
		isOpen: current,
		press: (id, e) => {
			const what = clickIntent(selection.length, e);
			if (what === "range") {
				setSelection((s) => updateSelection(s, onScreen, id, anchor.current, "range"));
			} else if (what === "toggle") {
				// With something selected, pressing keeps selecting (open: double click or the menu).
				setSelection((s) => updateSelection(s, onScreen, id, null, "toggle"));
				anchor.current = id;
			} else {
				open(id);
			}
		},
		toggle: (id, e) => {
			if (e?.shiftKey) {
				setSelection((s) => updateSelection(s, onScreen, id, anchor.current, "range"));
				return;
			}
			setSelection((s) => updateSelection(s, onScreen, id, null, "toggle"));
			anchor.current = id;
		},
		// With a finger: long-pressing a deck enters selection mode with it selected; afterwards taps
		// add or remove (`pulsar`, with something selected).
		enterSelection: (id) => {
			setSelection((s) => enterSelection(s, id));
			anchor.current = id;
		},
		toggleMark: (ids, enabled) =>
			setSelection((s) =>
				enabled ? [...new Set([...s, ...ids])] : s.filter((x) => !ids.includes(x)),
			),
		open: open,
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
				if (e.key === "Escape" && el === searchRef.current && filters.text) {
					updateFilters({ text: "" });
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
	}, [onScreen, selection, filters.text, updateFilters]);

	return (
		<DeckActionsContext.Provider value={actions}>
			<DeckSelectionContext.Provider value={sel}>
				<section className="flex h-full min-h-0 flex-col">
					<Toolbar
						ref={searchRef}
						title={t("Library")}
						actions={
							mobile ? (
								<Button size="sm" onClick={next}>
									<Icon icon="lucide:plus" />
									{t("New deck")}
								</Button>
							) : (
								<>
									<Button
										size="sm"
										variant="ghost"
										onClick={() => useSampleDecks.getState().show()}
									>
										<Icon icon="lucide:library-big" />
										{t("Sample decks…")}
									</Button>
									<Button size="sm" variant="ghost" onClick={openFreeSpace}>
										<Icon icon="lucide:hard-drive-download" />
										{t("Free up space")}
									</Button>
									<WithHelp
										content={t(
											"A .tapdeck is a deck with all its images in a single file, to pass it to another device or to a friend.",
										)}
									>
										<Button size="sm" variant="outline" onClick={importPackage}>
											<Icon icon="lucide:import" />
											{t("Import .tapdeck")}
										</Button>
									</WithHelp>
									<Button size="sm" onClick={next}>
										<Icon icon="lucide:plus" />
										{t("New deck")}
									</Button>
								</>
							)
						}
						menu={
							<>
								<MenuRow icon="lucide:import" text={t("Import .tapdeck")} onClick={importPackage} />
								<MenuRow
									icon="lucide:library-big"
									text={t("Sample decks…")}
									onClick={() => useSampleDecks.getState().show()}
								/>
								<MenuRow
									icon="lucide:hard-drive-download"
									text={t("Free up space")}
									onClick={openFreeSpace}
								/>
							</>
						}
					/>
					<div className="flex min-h-0 flex-1">
						{/* Mobile: the sidebar is a sheet (opened with “Tags”). */}
						{(prefs.sidebar || mobile) && (
							<Sidebar
								onNewTag={() => tagsUi.edit({ kind: "new", to: selection })}
								onEditTag={(tag) => tagsUi.edit({ kind: "edit", tag })}
								onRemoveTag={tagsUi.remove}
							/>
						)}
						<DecksArea
							org={organized}
							floating={
								selection.length > 0 && (
									<SelectionBar
										selection={selection}
										visibles={onScreen}
										onAll={() => setSelection(onScreen)}
										onDrop={() => setSelection([])}
										onRemove={() => setToRemove(selection)}
									/>
								)
							}
						/>
					</div>
				</section>

				<RenameDialog
					deck={rename}
					onClose={() => setRename(null)}
					onDone={guarded(async (id: string, name: string) => {
						await call("deck_rename", { id, name: name });
						if (id === useDeck.getState().deck?.id)
							useDeck.getState().setWithoutHistory({ name: name });
						await refresh();
					})}
				/>
				<NewDeckDialog
					isOpen={creating}
					onClose={() => setCreating(false)}
					onDone={(name) => void create(name)}
				/>
				<FreeSpaceDialog isOpen={freeing} onClose={() => setFreeing(false)} />
				<PropertiesDialog
					id={propertiesId}
					onClose={() => setPropertiesId(null)}
					onNewTag={(deckIds) => tagsUi.edit({ kind: "new", to: deckIds })}
				/>
				{tagsUi.dialogs}
				<ConfirmDelete
					ids={remove}
					onClose={() => setToRemove(null)}
					onConfirm={guarded(async () => {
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
	selection,
	visibles: visibleList,
	onAll: onSelectAll,
	onDrop: onClear,
	onRemove,
}: {
	selection: string[];
	visibles: string[];
	onAll: () => void;
	onDrop: () => void;
	onRemove: () => void;
}) {
	const { t } = useLang();
	const decks = useLibrary((s) => s.decks) ?? [];
	const chosen = decks.filter((d) => selection.includes(d.id));
	const first = chosen[0];
	const allFavorites = chosen.length > 0 && chosen.every((d) => d.pinned);
	const missing = visibleList.some((id) => !selection.includes(id));
	const mobile = useFormFactor().size === "phone";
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
					onClick={() => void useLibrary.getState().favorite(selection, !allFavorites)}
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
	onClose,
	onConfirm,
}: {
	ids: string[] | null;
	onClose: () => void;
	onConfirm: () => void;
}) {
	const { t } = useLang();
	const decks = useLibrary((s) => s.decks) ?? [];
	const deckName = useDeckName();
	const only = ids?.length === 1 ? decks.find((d) => d.id === ids[0]) : undefined;
	return (
		<ConfirmDialog
			isOpen={ids !== null}
			onClose={onClose}
			title={
				only
					? t("Delete “{n}”?", { n: deckName(only.name) })
					: t("Delete {n} decks?", { n: ids?.length ?? 0 })
			}
			description={
				only
					? t("The deck is removed from the library. This can't be undone.")
					: t("The decks are removed from the library. This can't be undone.")
			}
			action={t("Delete")}
			destructive
			onConfirm={onConfirm}
		/>
	);
}

/** "New deck": asks for its name before creating it (Enter creates it). */
function NewDeckDialog({
	isOpen,
	onClose,
	onDone,
}: {
	isOpen: boolean;
	onClose: () => void;
	onDone: (name: string) => void;
}) {
	const { t } = useLang();
	const [name, setName] = useState("");
	useEffect(() => {
		if (isOpen) setName("");
	}, [isOpen]);
	const done = () => {
		if (!name.trim()) return;
		onDone(name.trim());
		onClose();
	};
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog compact className="sm:max-w-sm" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("New deck")}</DialogTitle>
				</DialogHeader>
				<Input
					autoFocus
					value={name}
					placeholder={t("Deck name")}
					aria-label={t("Deck name")}
					onChange={(e) => setName(e.target.value)}
					onKeyDown={(e) => e.key === "Enter" && done()}
					className="text-sm"
				/>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cancel")}
					</Button>
					<Button size="sm" onClick={done} disabled={!name.trim()}>
						{t("Create")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

function RenameDialog({
	deck,
	onClose,
	onDone,
}: {
	deck: DeckSummary | null;
	onClose: () => void;
	onDone: (id: string, name: string) => void;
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
			<AdaptiveDialog compact className="sm:max-w-sm" unsavedChanges={false}>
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
