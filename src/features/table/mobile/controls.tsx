import { useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import * as op from "../operations";

/**
 * **«Pasar turno»** del móvil: un botón redondo arriba a la derecha, solo en
 * mi turno (no en el mulligan, ni mirando, ni en una repetición). Es el mismo
 * `Accion::PasarTurno` de siempre.
 */
export function PassTurnButton() {
	const { t } = useLang();
	const isMyTurn = useTable((s) => s.yo !== null && s.general?.turno.activo === s.yo);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const looking = useNet((s) => s.papel === "espectador");
	const replaying = useReplay((s) => s.activa !== null);
	if (!isMyTurn || mulligan || looking || replaying) return null;
	return (
		<Button
			size="icon"
			onClick={() => void op.passTurn()}
			aria-label={t("Pass turn")}
			// Del alto de la barra de arriba (que es compacta): más grande se comía el campo.
			className="absolute top-1 right-1 z-[7200] size-11 rounded-full shadow-xl"
			data-tutorial="mesa-pasar"
		>
			<Icon icon="lucide:skip-forward" className="size-5" />
		</Button>
	);
}

/**
 * **«Gira el teléfono»**: la mesa se juega en horizontal. En vertical sale un
 * aviso encima, que se quita con un toque; la orientación no se bloquea (el
 * resto de la app sí va en vertical). Durante el mulligan no sale: la mano inicial se
 * ve bien de pie.
 */
export function RotateNotice() {
	const { t } = useLang();
	const { horizontal } = useFormFactor();
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const [hidden, setHidden] = useState(false);
	if (horizontal || hidden || mulligan) return null;
	return (
		<div className="absolute inset-x-3 top-1/3 z-[9500] flex flex-col items-center gap-3 rounded-2xl border border-white/15 bg-black/85 p-5 text-center text-white shadow-2xl">
			<Icon icon="lucide:smartphone" className="size-12 rotate-90" />
			<p className="text-base font-semibold">{t("Rotate your phone")}</p>
			<p className="text-xs text-white/70">
				{t(
					"The table is played in landscape: it looks better and the hand and the battlefield fit.",
				)}
			</p>
			<Button variant="secondary" onClick={() => setHidden(true)}>
				{t("Continue in portrait")}
			</Button>
		</div>
	);
}
