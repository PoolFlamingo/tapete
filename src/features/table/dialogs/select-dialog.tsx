import { useEffect, useState } from "react";
import type { CardFilter } from "@/bindings/CardFilter";
import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Row, SelectField } from "@/components/fields";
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
import { useTable } from "@/stores/table-store";
import { FilterFields } from "../linked/filter-fields";
import { NO_FILTER } from "../linked/logic";
import { loadSubtypes } from "../linked/names";
import { useScreen } from "../screen";
import { cardsLike, type SelectFrom, selectionWith } from "../selecting";

const close = () => useScreen.getState().open(null);

/**
 * **Select by criteria**: everything the filter of an effect can ask for (types, color, abilities,
 * power…), to choose the cards of a battlefield. It says how many there are before choosing them.
 */
export function SelectDialog({ player, among }: { player: PlayerId; among: boolean }) {
	const { t, lang } = useLang();
	const selection = useTable((s) => s.selection);
	// Asked again when the table changes with it open (someone else plays).
	const cards = useTable((s) => s.cards);
	const [filter, setFilter] = useState<CardFilter>(NO_FILTER);
	const [from, setFrom] = useState<SelectFrom>(among ? "among" : "all");
	const [found, setFound] = useState<CardId[] | null>(null);
	useEffect(() => void loadSubtypes(lang), [lang]);
	useEffect(() => {
		let alive = true;
		const id = window.setTimeout(() => {
			void cardsLike(player, filter).then((ids) => alive && setFound(ids));
		}, 120);
		return () => {
			alive = false;
			window.clearTimeout(id);
		};
	}, [player, filter, cards]);
	const chosen = selection.length;
	const where: SelectFrom = chosen === 0 ? "all" : from;
	const ids = found === null ? null : selectionWith(where, selection, found);
	const nothing = ids === null || ids.length === 0 || (where === "add" && found?.length === 0);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Select by criteria")}</DialogTitle>
					<DialogDescription>
						{t("The cards on the battlefield that meet everything you ask for.")}
					</DialogDescription>
				</DialogHeader>
				<DialogBody className="flex flex-col gap-2.5">
					{chosen > 0 && (
						<Row label={t("Where to look")}>
							<SelectField
								value={from}
								onChange={setFrom}
								width="w-56"
								ariaLabel={t("Where to look")}
								options={[
									{ value: "all", label: t("The whole battlefield") },
									{ value: "among", label: t("Only among the {n} selected", { n: chosen }) },
									{ value: "add", label: t("Add them to the {n} selected", { n: chosen }) },
								]}
							/>
						</Row>
					)}
					<FilterFields filter={filter} onChange={setFilter} oneBattlefield />
				</DialogBody>
				<DialogFooter>
					<Button size="sm" variant="ghost" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button
						size="sm"
						disabled={nothing}
						onClick={() => {
							if (ids) useTable.getState().select(ids);
							close();
						}}
					>
						{nothing
							? found === null
								? t("Select##cards")
								: t("There is none like that")
							: t("Select {n} cards", { n: ids.length })}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
