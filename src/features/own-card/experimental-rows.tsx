import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { ownDataOf } from "@/features/design/groups";
import { groupedNames } from "@/features/table/unidentified";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useExperimental } from "@/stores/experimental-store";
import { useUi } from "@/stores/ui-store";
import { createMissing } from "./actions";

/**
 * The «Experimental cards» section of the list panel: make one from nothing, turn into proxies what
 * an earlier load of the list did not find, and look whether they are out yet.
 */
export function ExperimentalRows({ deckId, refreshKey }: { deckId: string; refreshKey: number }) {
	const { t, message } = useLang();
	const experimental = useExperimental();
	const own = useDeck((s) => s.deck?.cards.filter((c) => ownDataOf(c)).length ?? 0);
	const empty = useDeck(
		(s) => s.deck?.cards.filter((c) => ownDataOf(c)?.faces[0]?.typeLine.en === "").length ?? 0,
	);
	const [missing, setMissing] = useState<string[]>([]);
	const [working, setWorking] = useState(false);

	const read = useCallback(() => {
		call("deck_missing_names", { deck: deckId })
			.then(setMissing)
			.catch(() => setMissing([]));
	}, [deckId]);
	// Each time the deck is saved: a load notes what it did not find.
	useEffect(read, [read, refreshKey]);

	const create = async () => {
		setWorking(true);
		try {
			const n = await createMissing(missing);
			setMissing([]);
			useUi.getState().announce(t("{n} proxies created", { n }));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setWorking(false);
		}
	};

	return (
		<>
			{empty > 0 && (
				<p className="text-[11px] text-muted-foreground">
					{t("{n} cards only have their name: fill in their data from their menu.", {
						n: empty,
					})}
				</p>
			)}
			{experimental && missing.length > 0 && (
				<div className="flex flex-col gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
					<span className="break-words">
						{t("In the list but not in the deck, because they weren't found: {names}", {
							names: groupedNames(missing),
						})}
					</span>
					<Button size="sm" variant="outline" onClick={create} disabled={working}>
						<Icon
							icon={working ? "lucide:loader-2" : "game-icons:card-draw"}
							className={working ? "animate-spin" : undefined}
						/>
						{t("Create {n} proxies", { n: missing.length })}
					</Button>
				</div>
			)}
			<div className="grid grid-cols-2 gap-1.5">
				<Button
					size="sm"
					variant="outline"
					onClick={() => useUi.getState().open({ kind: "ownCard" })}
					disabled={!experimental}
				>
					<Icon icon="lucide:plus" />
					{t("New card")}
				</Button>
				<Button
					size="sm"
					variant="outline"
					onClick={() => useUi.getState().open({ kind: "released" })}
					disabled={own === 0}
				>
					<Icon icon="lucide:calendar-check" />
					{t("Are they out yet?")}
				</Button>
			</div>
		</>
	);
}
