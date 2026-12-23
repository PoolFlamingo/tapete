import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { ReleasedCard } from "@/bindings/ReleasedCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { StackingToggleGroup } from "@/components/stacking-toggle-group";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { ToggleGroupItem } from "@/components/ui/toggle-group";
import { ScrollRootContext } from "@/features/preview/visibility";
import { CardGrid } from "@/features/variants/card-grid";
import { call } from "@/lib/ipc";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { type OnRelease, ownNames, release } from "./actions";

/**
 * **Whether the experimental cards of the deck are out yet**: Rust asks Scryfall for their exact
 * names; the ones it has can be linked, keeping the image or design they have, or changed for the
 * official card.
 */
export function ReleasedDialog() {
	const isOpen = useUi((s) => s.dialog?.kind === "released");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().open(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

function Content() {
	const { t, message } = useLang();
	const [asked] = useState(() => ownNames(useDeck.getState().deck?.cards ?? []));
	const [found, setFound] = useState<ReleasedCard[] | null>(null);
	const [chosen, setChosen] = useState<Set<string>>(new Set());
	const [what, setWhat] = useState<OnRelease>("keep");
	const [working, setWorking] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const close = () => useUi.getState().open(null);
	useCloseGuardState({ inProgress: working, unsaved: false });

	useEffect(() => {
		let current = true;
		call("own_cards_released", { names: asked })
			.then((r) => {
				if (!current) return;
				setFound(r);
				setChosen(new Set(r.map((x) => x.card.id)));
			})
			.catch((e) => {
				if (!current) return;
				toast.error(message(e));
				useUi.getState().open(null);
			});
		return () => {
			current = false;
		};
	}, [asked, message]);

	const toggle = (id: string) =>
		setChosen((s) => {
			const n = new Set(s);
			if (!n.delete(id)) n.add(id);
			return n;
		});

	const apply = async () => {
		const some = (found ?? []).filter((r) => chosen.has(r.card.id));
		setWorking(true);
		let done = 0;
		try {
			for (const r of some) {
				await release(r, what);
				done++;
			}
			close();
		} catch (e) {
			toast.error(message(e));
			setWorking(false);
		}
		if (done > 0) useUi.getState().announce(t("{n} cards linked", { n: done }));
	};

	const still = asked.filter((n) => !found?.some((r) => r.name === n));

	return (
		<AdaptiveDialog
			className="flex max-h-[88vh] flex-col sm:max-w-3xl"
			busy={working}
			unsavedChanges={false}
		>
			<DialogHeader>
				<DialogTitle>{t("Are they out yet?")}</DialogTitle>
				<DialogDescription>
					{t(
						"The experimental cards of this deck that Scryfall already has. From then on they have a price, legality and everything else.",
					)}
				</DialogDescription>
			</DialogHeader>
			<DialogBody className="min-h-48" onViewportChange={setViewport}>
				<ScrollRootContext.Provider value={viewport}>
					{found === null ? (
						<p className="flex items-center justify-center gap-2 py-16 text-xs text-muted-foreground">
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
							{t("Asking Scryfall…")}
						</p>
					) : (
						<div className="flex flex-col gap-3">
							{found.length > 0 ? (
								<CardGrid
									cards={found.map((r) => r.card)}
									chosen={chosen}
									onPick={(c) => toggle(c.id)}
								/>
							) : (
								<p className="pt-12 text-center text-xs text-muted-foreground">
									{t("None of them is out yet.")}
								</p>
							)}
							{still.length > 0 && (
								<p className="px-1.5 text-[11px] text-muted-foreground">
									{t("Not out yet: {names}", { names: still.join(", ") })}
								</p>
							)}
						</div>
					)}
				</ScrollRootContext.Provider>
			</DialogBody>
			{found && found.length > 0 && (
				// In a box: a dialog takes the least width away from its own children, and the group
				// measures itself with it.
				<div>
					<StackingToggleGroup
						type="single"
						variant="outline"
						size="sm"
						value={what}
						onValueChange={(v) => v && setWhat(v as OnRelease)}
					>
						<ToggleGroupItem value="keep" className="text-xs">
							{t("Link and keep my image or design")}
						</ToggleGroupItem>
						<ToggleGroupItem value="replace" className="text-xs">
							{t("Change it for the official card")}
						</ToggleGroupItem>
					</StackingToggleGroup>
				</div>
			)}
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={close} disabled={working}>
					{found?.length ? t("Cancel") : t("Close")}
				</Button>
				{found && found.length > 0 && (
					<Button size="sm" onClick={apply} disabled={working || chosen.size === 0}>
						{working ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:link-2" />
						)}
						{what === "keep" ? t("Link") : t("Change")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
