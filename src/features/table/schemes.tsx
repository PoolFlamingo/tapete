import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { useShallow } from "zustand/react/shallow";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cardsIn, countIn, useTable } from "@/stores/table-store";
import { perform, zoneOf } from "./actions";
import { CardImage, visibleFace } from "./card-image";
import { enlargeHandlers } from "./enlarge";
import { PanelHeader } from "./panel-header";
import { isArchenemy } from "./planar";
import { useMobileTable } from "./table-format";

/**
 * **The archenemy's schemes** (Archenemy): how many are left in the deck, those
 * set in motion and the buttons to set one in motion and abandon it, which are
 * theirs only. At the start of their turn, a notice reminds them to set one in
 * motion.
 */
export function SchemesPanel() {
	const archenemy = useTable((s) => s.variants?.archenemy ?? null);
	return archenemy === null ? null : <SchemeList archenemy={archenemy} />;
}

function SchemeList({ archenemy }: { archenemy: number }) {
	const { t } = useLang();
	const me = useTable((s) => s.me);
	const mine = isArchenemy(archenemy, me);
	const inDeck = useTable((s) => countIn(s, zoneOf(archenemy, "schemes")));
	const ongoing = useTable(useShallow((s) => cardsIn(s, zoneOf(archenemy, "ongoingSchemes"))));
	const turn = useTable((s) => s.general?.turn);
	const isDue = turn?.active === archenemy && (turn?.number ?? 0) > 0;
	const notified = useRef(-1);
	useEffect(() => {
		if (!mine || !isDue || inDeck === 0 || !turn || notified.current === turn.number) return;
		notified.current = turn.number;
		toast.info(t("It's your archenemy turn: set a scheme in motion."), {
			action: {
				label: t("Set in motion"),
				onClick: () => void perform({ type: "setInMotion" }),
			},
		});
	}, [mine, isDue, inDeck, turn, t]);
	const mobile = useMobileTable();
	const [collapsed, setCollapsed] = useState(false);
	if (inDeck === 0 && ongoing.length === 0) return null;
	const show = !(mobile && collapsed);
	return (
		<div
			className="flex w-48 flex-col gap-1.5 rounded-lg border border-white/10 bg-black/60 p-2 text-white shadow-lg backdrop-blur-md"
			data-tutorial="mesa-planes"
		>
			<PanelHeader
				title={t("Schemes in motion")}
				subtitle={t("{cuantos} in the deck", { cuantos: inDeck })}
				collapsible={mobile}
				collapsed={!show}
				onCollapse={setCollapsed}
			/>
			{show && (
				<>
					<ul className="flex max-h-44 flex-col gap-1.5">
						{ongoing.map((id) => (
							<SchemeCard key={id} id={id} mine={mine} />
						))}
					</ul>
					<Button
						size="sm"
						disabled={!mine || inDeck === 0}
						onClick={() => void perform({ type: "setInMotion" })}
					>
						{t("Set in motion")}
					</Button>
				</>
			)}
		</div>
	);
}

function SchemeCard({ id, mine }: { id: number; mine: boolean }) {
	const { t } = useLang();
	const c = useTable((s) => s.cards[id]);
	if (!c) return null;
	return (
		<li className="flex items-center gap-1.5">
			<button
				type="button"
				className="aspect-[88/63] w-20 shrink-0 overflow-hidden rounded border border-white/15"
				// With a finger, the tap only inspects (which already shows it): reading enlarged is
				// for the mouse, on hover.
				{...enlargeHandlers(id, false)}
				onClick={() => useTable.getState().inspect(id)}
				aria-label={c.origin?.name ?? t("Scheme")}
			>
				<CardImage image={visibleFace(c)} width={146} name={c.origin?.name} />
			</button>
			<Button
				size="sm"
				variant="ghost"
				className="h-6 px-1.5 text-[11px] text-white hover:bg-white/10 hover:text-white"
				disabled={!mine}
				onClick={() => void perform({ type: "abandonScheme", card: id })}
			>
				{t("Abandon")}
			</Button>
		</li>
	);
}
