import { useMemo, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { type TableDialog, useScreen } from "../screen";

type PileKind = "arriba" | "abajo" | "cementerio" | "exilio";

/**
 * **Look, scry and surveil** (`capturas/pablo/15`): the cards being looked at
 * (those Rust has shown the player) are split between top (in order), bottom,
 * graveyard and exile, and confirmed with `Reorder`. Closing without confirming
 * leaves them where they were (and they are forgotten).
 */
export function LookDialog({ d }: { d: Extract<TableDialog, { kind: "mirar" }> }) {
	const { t } = useLang();
	const library = useTable((s) => s.zones[`${d.source}:library`]);
	const cards = useTable((s) => s.cards);
	// The looked-at ones, in their order in the library (top to bottom).
	const lookedAt = useMemo(
		() =>
			(library?.visible ?? [])
				.filter(([, id]) => cards[id]?.gaze)
				.sort(([a], [b]) => a - b)
				.map(([, id]) => id),
		[library, cards],
	);
	const [assignment, setAssignment] = useState<Record<CardId, PileKind>>({});
	const [order, setOrder] = useState<CardId[] | null>(null);
	const list = order ?? (d.from === "bottom" ? [...lookedAt].reverse() : lookedAt);
	const locate = (id: CardId): PileKind =>
		assignment[id] ?? (d.from === "bottom" ? "abajo" : "arriba");
	const close = () => {
		useScreen.getState().open(null);
		void perform({ type: "stopLooking", from: d.source });
	};
	const confirm = () => {
		const from = (p: PileKind) => list.filter((id) => locate(id) === p);
		useScreen.getState().open(null);
		void perform({
			type: "reorder",
			from: d.source,
			top: from("arriba"),
			bottom: from("abajo"),
			graveyard: from("cementerio"),
			exile: from("exilio"),
		});
	};
	const moveUp = (i: number, delta: number) => {
		const v = [...list];
		const j = i + delta;
		if (j < 0 || j >= v.length) return;
		[v[i], v[j]] = [v[j] as CardId, v[i] as CardId];
		setOrder(v);
	};
	const options: { stack: PileKind; icon: React.ReactNode; name: string }[] = [
		{
			stack: "arriba",
			icon: <Icon icon="lucide:arrow-up" className="size-3.5" />,
			name: t("Top"),
		},
		{
			stack: "abajo",
			icon: <Icon icon="lucide:arrow-down" className="size-3.5" />,
			name: t("Bottom"),
		},
		{
			stack: "cementerio",
			icon: <Icon icon="game-icons:tombstone" className="size-3.5" />,
			name: t("Graveyard"),
		},
		{
			stack: "exilio",
			icon: <Icon icon="lucide:trash-2" className="size-3.5" />,
			name: t("Exile"),
		},
	];
	const title = d.mode === "escrutar" ? t("Scry") : d.mode === "vigilar" ? t("Surveil") : t("Look");
	const allowed =
		d.mode === "escrutar"
			? options.filter((o) => o.stack === "arriba" || o.stack === "abajo")
			: d.mode === "vigilar"
				? options.filter((o) => o.stack === "arriba" || o.stack === "cementerio")
				: options;
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-3xl" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{title}</DialogTitle>
					<DialogDescription>
						{t("The ones going on top stay in this order (the first one on the very top).")}
					</DialogDescription>
				</DialogHeader>
				<ScrollArea viewportClassName="max-h-[60vh]">
					<div className="flex flex-wrap gap-2.5 p-1">
						{list.map((id, i) => {
							const c = cards[id];
							if (!c) return null;
							return (
								<div key={id} className="flex w-36 flex-col gap-1">
									<div
										className={cn(
											"h-[200px] overflow-hidden rounded-carta",
											locate(id) !== "arriba" && "opacity-60",
										)}
										{...enlargeHandlers(id)}
									>
										<CardImage image={visibleFace(c, true)} width={244} name={c.origin?.name} />
									</div>
									<div className="flex justify-center gap-1">
										<Button
											size="icon-sm"
											variant="ghost"
											onClick={() => moveUp(i, -1)}
											aria-label={t("Earlier")}
										>
											<Icon icon="lucide:chevron-up" className="size-3.5" />
										</Button>
										<Button
											size="icon-sm"
											variant="ghost"
											onClick={() => moveUp(i, 1)}
											aria-label={t("Later")}
										>
											<Icon icon="lucide:chevron-down" className="size-3.5" />
										</Button>
									</div>
									<div className="grid grid-cols-2 gap-1">
										{allowed.map((o) => (
											<Button
												key={o.stack}
												size="sm"
												variant={locate(id) === o.stack ? "default" : "outline"}
												className="h-6 px-1 text-[10px]"
												onClick={() => setAssignment({ ...assignment, [id]: o.stack })}
											>
												{o.icon}
												{o.name}
											</Button>
										))}
									</div>
								</div>
							);
						})}
						{list.length === 0 && (
							<p className="p-4 text-xs text-muted-foreground">
								{t("There are no cards left there.")}
							</p>
						)}
					</div>
				</ScrollArea>
				<DialogFooter>
					<Button variant="outline" onClick={close}>
						{t("Leave them as they are")}
					</Button>
					<Button onClick={confirm} disabled={list.length === 0}>
						{t("Confirm")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
