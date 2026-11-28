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
 * **The ghost's card, large.** The ghost's cards are not on the table (they have
 * no `CardId`), so they do not go through `LargeView`: they are pointed at by
 * their name (`useScreen`, `fantasma`) from the reaction notice, the log and the
 * ghost button's list, and this view shows them at the size of the large view
 * from Settings, on the same side as that one and above the notice.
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
					// With a finger, tapping it closes it without the tap passing to what is underneath.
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
						aria-label={t("Close")}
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
 * The handlers to point at a ghost's card by its name. If what is pointed at
 * disappears (the reaction resolves) without releasing the pointer, the view
 * removes itself.
 */
export function useGhostCardHover(name: string) {
	useEffect(
		() => () => {
			if (useScreen.getState().fantasma === name) useScreen.getState().setFantasma(null);
		},
		[name],
	);
	return {
		// touch: a tap (`onPointerUp` with a finger); entering and leaving are for the mouse.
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
