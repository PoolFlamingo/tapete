import { type PointerEvent, useEffect } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { type EnlargeEvent, enlargedWidth, hoverAfter, useCloseOnOutsideTap } from "../enlarge";
import { MobileEnlargedCard } from "../mobile-enlarged-card";
import { PANEL_WIDTH, useScreen } from "../screen";
import { useMobileTable } from "../table-format";
import { TopLayer } from "../top-layer";
import { GhostCardView } from "./ghost-card";

/**
 * **La carta del fantasma en grande.** Las cartas del fantasma no están en la
 * mesa (no tienen `IdCarta`), así que no pasan por `VistaGrande`: se señalan
 * por su nombre (`usePantalla.fantasma`) desde el aviso de la reacción, el
 * registro y la lista del botón del fantasma, y esta vista las enseña al
 * tamaño de la vista grande de Ajustes, al mismo lado que aquella y por
 * encima del aviso.
 */
export function GhostPreview() {
	const name = useScreen((s) => s.fantasma);
	const widthSetting = useUi((s) => s.mesa.vistaGrande);
	const { t } = useLang();
	const { tactil: isTouch } = useFormFactor();
	const mobile = useMobileTable();
	const sidePanel = useScreen((s) => s.panel !== null) && !mobile;
	useCloseOnOutsideTap(isTouch && name !== null, closeGhost);
	if (name === null) return null;
	if (mobile) {
		return (
			<TopLayer>
				<MobileEnlargedCard
					caras={1}
					cara={() => <GhostCardView nombre={name} ancho={488} className="size-full" contener />}
					aLaIzquierda={false}
					onCerrar={closeGhost}
				/>
			</TopLayer>
		);
	}
	const width = isTouch ? enlargedWidth(widthSetting, window.innerHeight) : widthSetting;
	return (
		<TopLayer>
			<div
				className="pointer-events-none absolute top-14 right-3"
				style={{
					width: width,
					height: (width * 88) / 63,
					...(sidePanel ? { right: PANEL_WIDTH + 20 } : {}),
				}}
			>
				<div
					// Con el dedo, tocarla la cierra sin que el toque pase a lo de debajo.
					{...(isTouch
						? {
								"data-lee-cierra": "",
								onPointerDown: (e: React.PointerEvent) => e.stopPropagation(),
								onClick: (e: React.MouseEvent) => {
									e.stopPropagation();
									closeGhost();
								},
							}
						: {})}
					className={cn(
						"size-full overflow-hidden rounded-carta shadow-2xl",
						isTouch && "pointer-events-auto",
					)}
				>
					<GhostCardView nombre={name} ancho={488} className="size-full" />
				</div>
				{isTouch && (
					<Button
						size="icon-sm"
						variant="secondary"
						onPointerDown={(e) => e.stopPropagation()}
						onClick={closeGhost}
						aria-label={t("Cerrar")}
						data-lee-cierra=""
						className="pointer-events-auto absolute -top-2 -left-2 !min-h-8 !min-w-8 rounded-full shadow-lg"
					>
						<Icon icon="lucide:x" className="size-4" />
					</Button>
				)}
			</div>
		</TopLayer>
	);
}

function closeGhost() {
	useScreen.getState().setFantasma(null);
}

/**
 * Los manejadores para señalar la carta de un fantasma por su nombre. Si lo
 * señalado desaparece (la reacción se resuelve) sin soltar el puntero, la vista
 * se quita sola.
 */
export function useGhostCardHover(name: string) {
	useEffect(
		() => () => {
			if (useScreen.getState().fantasma === name) useScreen.getState().setFantasma(null);
		},
		[name],
	);
	return {
		// táctil: un toque (`onPointerUp` con el dedo); entrar y salir son del ratón.
		onPointerEnter: (e: PointerEvent) => applyEnlarge(name, "entra", e.pointerType),
		onPointerLeave: (e: PointerEvent) => applyEnlarge(name, "sale", e.pointerType),
		onPointerUp: (e: PointerEvent) => applyEnlarge(name, "toque", e.pointerType),
		"data-lee": "" as const,
	};
}

function applyEnlarge(name: string, enlargeEvent: EnlargeEvent, kind: string) {
	const screen = useScreen.getState();
	const next = hoverAfter(screen.fantasma, name, enlargeEvent, kind);
	if (next !== undefined && next !== screen.fantasma) screen.setFantasma(next);
}
