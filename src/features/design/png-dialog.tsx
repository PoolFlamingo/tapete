import { useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { DesignLang } from "@/bindings/DesignLang";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Flag } from "@/components/emoji";
import { Row } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { safeName } from "@/features/export/actions";
import { chooseImagesDestination } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { LANGUAGES } from "@/lib/languages";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { useIsMobile } from "@/lib/platform";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { completeLanguage, rebuildThumbnails } from "./renumber";

/**
 * **Export images**: the designed cards as PNG, at the exact cut size and at 300, 600 or 900 DPI,
 * each chosen language in its own folder (`es/`, `fr/`…) inside the chosen folder. Copies of a card
 * come out once. A language the cards are missing is completed first.
 */
export function PngDialog() {
	const isOpen = useUi((s) => s.dialog?.kind === "exportPng");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().open(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

function Content() {
	const { t, message } = useLang();
	// On Android there are no folders to choose: a ZIP comes out.
	const mobile = useIsMobile();
	const cards = useDeck((s) => s.deck?.cards ?? []);
	const deckLang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const selection = useUi((s) => s.selection);
	const [scope, setScope] = useState<"all" | "selection">(
		selection.length > 1 ? "selection" : "all",
	);
	const [ppi, setPpi] = useState("600");
	const [languages, setLanguages] = useState<DesignLang[]>([deckLang]);
	const [progress, setProgress] = useState<{ doneCount: number; total: number } | null>(null);
	const jobId = useRef<number | null>(null);

	const chosenCards = useMemo(() => {
		const sel = new Set(selection);
		return cards.filter((c) => c.design && (scope === "all" || sel.has(c.id)));
	}, [cards, selection, scope]);

	const runExport = async () => {
		// Android has no folder picker: a ZIP comes out with the same per-language folders, which is
		// saved or shared.
		const folder = await chooseImagesDestination({
			title: t("Export images"),
			name: safeName(useDeck.getState().deck?.name ?? "deck", "zip"),
		});
		if (!folder) return;
		// In the order of the table, not of the clicks.
		const langs = LANGUAGES.map((i) => i.code).filter((l) => languages.includes(l));
		setProgress({ doneCount: 0, total: 0 });
		try {
			// The languages other than Spanish and English, completed first.
			const ids = new Set(chosenCards.map((c) => c.id));
			const others = langs.filter((l) => l !== "es" && l !== "en");
			for (const l of others) await completeLanguage(l, t, message, ids);
			if (others.length > 0) await rebuildThumbnails();
			const readyCards = (useDeck.getState().deck?.cards ?? []).filter((c) => ids.has(c.id));
			const { jobId: id, fin: end } = await runJob(
				"designpng://progress",
				"designpng://done",
				() =>
					call("design_export_png", {
						cards: readyCards,
						folder: folder,
						cardSize: useDeck.getState().deck?.settings.cardSize ?? { widthMm: 63, heightMm: 88 },
						dpi: Number(ppi),
						langs,
						// The seal looks as the deck's export panel says.
						seal: useDeck.getState().deck?.settings.seal ?? null,
					}),
				(p) => setProgress({ doneCount: p.done, total: p.total }),
			);
			jobId.current = id;
			const final = await end;
			jobId.current = null;
			if (final.error) {
				if (final.error.code !== "Cancelled") toast.error(message(final.error));
				setProgress(null);
				return;
			}
			useUi.getState().announce(t("{n} images exported", { n: final.files }));
			if (folder.startsWith("content://")) {
				toast.success(t("{n} images exported", { n: final.files }), {
					action: {
						label: t("Share"),
						onClick: () => void call("file_share", { path: folder }),
					},
				});
			}
			if (useUi.getState().dialog?.kind === "exportPng") useUi.getState().open(null);
		} catch (e) {
			toast.error(message(e));
			setProgress(null);
		}
	};

	const cancel = () => {
		if (jobId.current !== null) void call("job_cancel", { jobId: jobId.current });
	};

	const running = progress !== null;
	useCloseGuardState({ inProgress: running, unsaved: false });
	return (
		<AdaptiveDialog className="sm:max-w-md" busy={running} onInterrupt={cancel}>
			<DialogHeader>
				<DialogTitle>{t("Export images")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"Each designed card as a PNG, at the exact cut size. Each language goes to its own folder (“es”, “fr”…) inside the one you choose, named “number - name”.",
					)}
				</DialogDescription>
			</DialogHeader>
			<div className="flex flex-col gap-2.5">
				{selection.length > 1 && (
					<ToggleGroup
						type="single"
						size="sm"
						value={scope}
						onValueChange={(v) => (v === "all" || v === "selection") && setScope(v)}
						disabled={running}
					>
						<ToggleGroupItem value="all" className="px-3 text-xs">
							{t("The whole deck")}
						</ToggleGroupItem>
						<ToggleGroupItem value="selection" className="px-3 text-xs">
							{t("Only the selected ones")}
						</ToggleGroupItem>
					</ToggleGroup>
				)}
				<Row label={t("Quality")}>
					<ToggleGroup type="single" size="sm" value={ppi} onValueChange={(v) => v && setPpi(v)}>
						{["300", "600", "900"].map((v) => (
							<ToggleGroupItem key={v} value={v} className="px-2.5 text-xs">
								{v}
							</ToggleGroupItem>
						))}
					</ToggleGroup>
				</Row>
				<div className="flex flex-col gap-1.5">
					<span className="text-xs font-medium">{t("Languages")}</span>
					<div className="grid grid-cols-3 gap-1 p-1">
						{LANGUAGES.map((i) => (
							<label
								key={i.code}
								className="flex min-w-0 items-center gap-1.5 text-xs"
								lang={i.locale}
							>
								<Checkbox
									checked={languages.includes(i.code)}
									disabled={running}
									onCheckedChange={(v) =>
										setLanguages((ls) =>
											v === true ? [...ls, i.code] : ls.filter((l) => l !== i.code),
										)
									}
								/>
								<Flag country={i.country} alt="" />
								<span className="truncate">{i.native}</span>
							</label>
						))}
					</div>
				</div>
				<p className="text-xs text-muted-foreground">
					{chosenCards.length === 0
						? t("There are no designed cards.")
						: t("{n} designed cards", { n: chosenCards.length })}
				</p>
				{progress && <Progress value={(progress.doneCount * 100) / Math.max(1, progress.total)} />}
			</div>
			<DialogFooter>
				{running ? (
					<Button size="sm" variant="outline" onClick={cancel}>
						{t("Cancel")}
					</Button>
				) : (
					<Button
						size="sm"
						onClick={runExport}
						disabled={chosenCards.length === 0 || languages.length === 0}
					>
						<Icon icon="lucide:folder-open" />
						{mobile ? t("Choose where to save the ZIP and export") : t("Choose folder and export")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
