import { useState } from "react";
import { toast } from "sonner";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { cancelJob } from "@/features/decklist/actions";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { openDeck } from "@/stores/deck-store";
import { useJob } from "@/stores/job-store";
import { useUi } from "@/stores/ui-store";
import { ColorIdentityPips } from "./parts";
import { addSampleDeck } from "./sample-actions";
import { SAMPLE_DECKS, type SampleDeck } from "./sample-decks";
import { useSampleDecks } from "./sample-store";

/**
 * **Sample decks**: ten Commander decks (mono and two-colour) with commanders that have a
 * personality. “Add to my library” creates the deck and resolves its list with Scryfall like
 * “Load list”, so whoever has just installed the app can play against the ghost without building
 * anything.
 */
export function SampleDecksDialog() {
	const isOpen = useSampleDecks((s) => s.isOpen);
	const hide = useSampleDecks((s) => s.hide);
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && hide()}>
			{isOpen && <Content onClose={hide} />}
		</Dialog>
	);
}

function Content({ onClose }: { onClose: () => void }) {
	const { t, message } = useLang();
	const job = useJob((s) => s.current);
	const [adding, setAdding] = useState<string | null>(null);
	const [added, setAdded] = useState<Set<string>>(new Set());
	useCloseGuardState({ inProgress: adding !== null, unsaved: false });

	const add = async (sample: SampleDeck) => {
		setAdding(sample.id);
		try {
			const r = await addSampleDeck(sample, t(sample.title), t);
			if (!r) return;
			setAdded((a) => new Set(a).add(sample.id));
			toast.success(t("“{name}” added to your library", { name: t(sample.title) }), {
				action: {
					label: t("Open"),
					onClick: () => {
						onClose();
						void openDeck(r.deck.id).then(() => useUi.getState().setView("deck"));
					},
				},
			});
			if (r.missing.length > 0)
				toast.warning(t("Not found: {names}", { names: r.missing.slice(0, 5).join(", ") }));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setAdding(null);
		}
	};

	return (
		<AdaptiveDialog className="text-xs sm:max-w-xl" unsavedChanges={false} busy={adding !== null}>
			<DialogHeader>
				<DialogTitle>{t("Sample decks")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"Ten ready-made Commander decks, one or two colours, to try the table without building one.",
					)}
				</DialogDescription>
			</DialogHeader>
			<DialogBody>
				<ul className="flex flex-col gap-2.5 p-1">
					{SAMPLE_DECKS.map((d) => (
						<li
							key={d.id}
							className="flex min-w-0 items-center gap-2.5 rounded-lg border p-2.5"
							data-sample-deck={d.id}
						>
							<div className="flex min-w-0 flex-1 flex-col gap-1">
								<div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
									<span className="min-w-0 truncate text-sm font-medium">{t(d.title)}</span>
									<ColorIdentityPips colors={d.colors} />
								</div>
								<span className="min-w-0 truncate text-muted-foreground">{d.commander}</span>
								<span className="text-muted-foreground">{t(d.blurb)}</span>
								{adding === d.id && job && (
									<Progress
										value={job.total > 0 ? Math.round((job.doneCount / job.total) * 100) : 0}
										className="mt-1"
									/>
								)}
							</div>
							<Button
								size="xs"
								variant={added.has(d.id) ? "secondary" : "outline"}
								className="min-w-0 shrink-0"
								disabled={adding !== null}
								onClick={() => void add(d)}
								aria-label={t("Add “{name}” to my library", { name: t(d.title) })}
							>
								{adding === d.id ? (
									<Icon icon="lucide:loader-2" className="animate-spin" />
								) : (
									<Icon icon={added.has(d.id) ? "lucide:check" : "lucide:plus"} />
								)}
								{added.has(d.id) ? t("Added") : t("Add to my library")}
							</Button>
						</li>
					))}
				</ul>
			</DialogBody>
			<DialogFooter>
				{adding !== null && (
					<Button size="sm" variant="outline" onClick={cancelJob}>
						{t("Cancel")}
					</Button>
				)}
				<Button size="sm" variant="outline" onClick={onClose} disabled={adding !== null}>
					{t("Close")}
				</Button>
			</DialogFooter>
		</AdaptiveDialog>
	);
}
