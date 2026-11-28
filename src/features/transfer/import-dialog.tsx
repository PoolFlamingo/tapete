import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { ReadPackage } from "@/bindings/ReadPackage";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useLibrary } from "@/features/library/store";
import { call } from "@/lib/ipc";
import { lendDeck, openDeck, type ReturnDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { useImageDownload } from "./images";
import {
	anythingLeft,
	type Choice,
	canRespond,
	errorText,
	initialChoices,
	replacedDecks,
	toDecisions,
} from "./logic";
import { DeckOffer } from "./offer";
import { ImagesProgressBar } from "./parts";
import { useTransferUi } from "./store";

/**
 * **Import a `.pbdeck`** (the picker or “Open with…” from another app): shows what it brings and
 * asks the same as when receiving from another device —with proxies or only the original cards, and
 * if you already have that deck, replace it or keep both—. Rust reads it without importing
 * (`package_read`) and imports it with what was chosen (`package_import`).
 */
export function ImportDialog() {
	const d = useTransferUi((s) => (s.dialog?.kind === "importar" ? s.dialog : null));
	const close = useTransferUi((s) => s.close);
	return (
		<Dialog open={d !== null} onOpenChange={(o) => !o && close()}>
			{d && <Content key={d.path} path={d.path} onClose={close} />}
		</Dialog>
	);
}

function Content({ path, onClose }: { path: string; onClose: () => void }) {
	const { t, message } = useLang();
	const [loadedPackage, setLoadedPackage] = useState<ReadPackage | null>(null);
	const [failure, setFailure] = useState<string | null>(null);
	const [chosen, setChosen] = useState<Choice[]>([]);
	const [importing, setImporting] = useState(false);
	const [done, setDone] = useState<{ id: string; name: string } | null>(null);
	const { progress: progressValue, failed: failedCount, request: fetchNow } = useImageDownload();

	useEffect(() => {
		let alive = true;
		call("package_read", { path: path })
			.then((p) => {
				if (!alive) return;
				setLoadedPackage(p);
				setChosen(initialChoices([{ deck: p.deck, conflict: p.conflict }]));
			})
			.catch((e) => alive && setFailure(errorText(e, t, message)));
		return () => {
			alive = false;
		};
	}, [path, t, message]);

	const offer = loadedPackage
		? [{ deck: loadedPackage.deck, conflict: loadedPackage.conflict }]
		: [];
	const ready = loadedPackage !== null && canRespond(offer, chosen) && anythingLeft(chosen);

	const importDeck = async () => {
		if (!loadedPackage) return;
		const [dec] = toDecisions(offer, chosen);
		if (!dec || dec.choice === "no") return;
		setImporting(true);
		// If it replaces the open deck: pending changes are saved first and, at the end, the screen
		// reads it again from Rust (without overwriting it).
		const [replacedId] = replacedDecks(offer, chosen);
		let giveBack: ReturnDeck | null = null;
		try {
			if (replacedId) giveBack = await lendDeck(replacedId, { keepExisting: false });
			const r = await call("package_import", {
				path: path,
				choice: dec.choice,
				resolution: dec.resolution,
			});
			await useLibrary.getState().refresh();
			setDone({ id: r.deckId, name: r.name });
			if (r.missingImages > 0) fetchNow([r.deckId]);
			else
				toast.success(t("“{nombre}” imported", { nombre: r.name }), {
					action: { label: t("Open"), onClick: () => void open(r.deckId) },
				});
		} catch (e) {
			toast.error(errorText(e, t, message));
		} finally {
			await giveBack?.();
			setImporting(false);
		}
	};
	const open = async (id: string) => {
		try {
			await openDeck(id);
			useUi.getState().setView("deck");
			onClose();
		} catch (e) {
			toast.error(message(e));
		}
	};

	return (
		<AdaptiveDialog className="text-xs sm:max-w-lg" unsavedChanges={false}>
			<DialogHeader>
				<DialogTitle>{t("Import a deck")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t("Choose what you want to keep from this file.")}
				</DialogDescription>
			</DialogHeader>
			<DialogCuerpo>
				{failure ? (
					<p className="p-1 text-destructive">{failure}</p>
				) : !loadedPackage ? (
					<div className="flex items-center justify-center gap-2 p-6 text-muted-foreground">
						<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						{t("Reading the file…")}
					</div>
				) : done ? (
					<div className="flex flex-col gap-2 p-1">
						<p className="font-medium">{t("“{nombre}” imported", { nombre: done.name })}</p>
						<ImagesProgressBar progress={progressValue} failed={failedCount} />
					</div>
				) : (
					<DeckOffer
						offer={offer}
						chosen={chosen}
						onChange={(i, e) => setChosen((v) => v.map((x, j) => (j === i ? e : x)))}
					/>
				)}
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={onClose}>
					{done || failure ? t("Close") : t("Cancel")}
				</Button>
				{done ? (
					<Button size="sm" onClick={() => void open(done.id)} disabled={progressValue !== null}>
						{t("Open")}
					</Button>
				) : (
					<Button size="sm" onClick={() => void importDeck()} disabled={!ready || importing}>
						{importing && <Icon icon="lucide:loader-2" className="animate-spin" />}
						{t("Import")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
