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
 * **Los planes del archienemigo** (Archenemy): cuántos le quedan en el mazo,
 * los que tiene en marcha y los botones de ponerlo en marcha y abandonarlo,
 * que son solo suyos. Al empezar su turno, un aviso le recuerda poner uno
 * en marcha.
 */
export function SchemesPanel() {
	const archenemy = useTable((s) => s.variantes?.archenemy ?? null);
	return archenemy === null ? null : <SchemeList archenemy={archenemy} />;
}

function SchemeList({ archenemy }: { archenemy: number }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo);
	const mine = isArchenemy(archenemy, me);
	const inDeck = useTable((s) => countIn(s, zoneOf(archenemy, "planes")));
	const ongoing = useTable(useShallow((s) => cardsIn(s, zoneOf(archenemy, "planesEnMarcha"))));
	const turn = useTable((s) => s.general?.turno);
	const isDue = turn?.activo === archenemy && (turn?.numero ?? 0) > 0;
	const notified = useRef(-1);
	useEffect(() => {
		if (!mine || !isDue || inDeck === 0 || !turn || notified.current === turn.numero) return;
		notified.current = turn.numero;
		toast.info(t("Es tu turno de archienemigo: pon en marcha un plan."), {
			action: {
				label: t("Poner en marcha"),
				onClick: () => void perform({ que: "ponerEnMarcha" }),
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
				titulo={t("Planes en marcha")}
				subtitulo={t("{cuantos} en el mazo", { cuantos: inDeck })}
				plegable={mobile}
				plegado={!show}
				onPlegar={setCollapsed}
			/>
			{show && (
				<>
					<ul className="flex max-h-44 flex-col gap-1.5">
						{ongoing.map((id) => (
							<SchemeCard key={id} id={id} mio={mine} />
						))}
					</ul>
					<Button
						size="sm"
						disabled={!mine || inDeck === 0}
						onClick={() => void perform({ que: "ponerEnMarcha" })}
					>
						{t("Poner en marcha")}
					</Button>
				</>
			)}
		</div>
	);
}

function SchemeCard({ id, mio: mine }: { id: number; mio: boolean }) {
	const { t } = useLang();
	const c = useTable((s) => s.cartas[id]);
	if (!c) return null;
	return (
		<li className="flex items-center gap-1.5">
			<button
				type="button"
				className="aspect-[88/63] w-20 shrink-0 overflow-hidden rounded border border-white/15"
				// Con el dedo, el toque solo inspecciona (que ya la enseña): leer en grande es
				// del ratón, al pasar por encima.
				{...enlargeHandlers(id, false)}
				onClick={() => useTable.getState().inspeccionar(id)}
				aria-label={c.origen?.nombre ?? t("Plan")}
			>
				<CardImage imagen={visibleFace(c)} ancho={146} nombre={c.origen?.nombre} />
			</button>
			<Button
				size="sm"
				variant="ghost"
				className="h-6 px-1.5 text-[11px] text-white hover:bg-white/10 hover:text-white"
				disabled={!mine}
				onClick={() => void perform({ que: "abandonarPlan", carta: id })}
			>
				{t("Abandonar")}
			</Button>
		</li>
	);
}
