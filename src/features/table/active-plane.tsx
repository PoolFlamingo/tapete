import { useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { cardsIn, countIn, useTable } from "@/stores/table-store";
import { perform, sharedZone } from "./actions";
import { CardImage, visibleFace } from "./card-image";
import { useEnlarge } from "./enlarge";
import { PanelHeader } from "./panel-header";
import { pendingPlaneswalk } from "./planar";
import { useMobileTable } from "./table-format";

/**
 * **El plano activo de Planechase**: la carta del plano, «Planeswalk» y el
 * dado planar con lo que cuesta la siguiente tirada. Sale solo con la
 * variante encendida (o si ya hay un plano activo).
 */
export function PlanarPanel() {
	const has = useTable(
		(s) => (s.variantes?.planechase ?? false) || countIn(s, sharedZone("planoActivo")) > 0,
	);
	return has ? <ActivePlane /> : null;
}

function ActivePlane() {
	const { t } = useLang();
	const active = useTable(useShallow((s) => cardsIn(s, sharedZone("planoActivo"))));
	const card = useTable((s) => (active[0] === undefined ? undefined : s.cartas[active[0]]));
	const inDeck = useTable((s) => countIn(s, sharedZone("planos")));
	const rolls = useTable((s) => s.general?.turno.tiradasPlanar ?? 0);
	const pending = useTable((s) => pendingPlaneswalk(s.registro));
	const still = useTable((s) => s.general?.mulligan != null);
	const enlarge = useEnlarge(card?.id ?? null);
	const mobile = useMobileTable();
	const [collapsed, setCollapsed] = useState(false);
	return (
		<div
			className="flex w-48 flex-col gap-1.5 rounded-lg border border-white/10 bg-black/60 p-2 text-white shadow-lg backdrop-blur-md"
			data-tutorial="mesa-plano"
		>
			<PanelHeader
				titulo={t("Plano activo")}
				subtitulo={t("{cuantos} en el mazo", { cuantos: inDeck })}
				plegable={mobile}
				plegado={mobile && collapsed}
				onPlegar={setCollapsed}
			/>
			{!(mobile && collapsed) && (
				<>
					<div
						className="aspect-[88/63] w-full overflow-hidden rounded-md border border-white/15 bg-black/40"
						{...enlarge}
					>
						{card ? (
							<CardImage imagen={visibleFace(card)} ancho={244} nombre={card.origen?.nombre} />
						) : (
							<p className="flex size-full items-center justify-center p-2 text-center text-[11px] text-white/60">
								{t("No hay planos: añade planos al deck.")}
							</p>
						)}
					</div>
					<div className="grid grid-cols-2 gap-1.5">
						<Button
							size="sm"
							variant={pending ? "default" : "secondary"}
							className={cn("px-1.5 text-[11px]", pending && "animate-pulse")}
							disabled={still || (active.length === 0 && inDeck === 0)}
							onClick={() => void perform({ que: "planeswalk" })}
						>
							{t("Planeswalk")}
						</Button>
						<Button
							size="sm"
							variant="secondary"
							className="px-1.5 text-[11px]"
							disabled={still}
							onClick={() => void perform({ que: "dadoPlanar" })}
						>
							{t("Dado planar")}
						</Button>
					</div>
					<p className="text-center text-[10px] text-white/60">
						{rolls === 0
							? t("La próxima tirada es gratis.")
							: t("La próxima tirada cuesta {coste}.", { coste: rolls })}
					</p>
				</>
			)}
		</div>
	);
}
