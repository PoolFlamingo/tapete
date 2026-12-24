import { type PointerEvent, useEffect } from "react";
import type { ImageRef } from "@/bindings/ImageRef";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { searchUrl } from "@/lib/image-url";
import { useLongPress } from "@/lib/long-press";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { CardImage } from "./card-image";
import { enlargedWidth, hasHover, swallowReleaseClick, useCloseOnOutsideTap } from "./enlarge";
import { MobileEnlargedCard } from "./mobile-enlarged-card";
import { PANEL_WIDTH, useScreen } from "./screen";
import { useMobileTable } from "./table-format";
import { TopLayer } from "./top-layer";

/**
 * A card that is **not on the table** (it has no `CardId`): a token of the deck or a Scryfall
 * result in «Create token». `key` tells one from another.
 */
export type LooseCard = { key: string; name: string } & (
	| { faces: ImageRef[] }
	/** A search result: the fingerprint of its image (`searchUrl`). */
	| { thumb: string }
);

/**
 * **The frame of the large view of a card that is not on the table**: at the size of the one from
 * Settings, on one side of the table and above the dialogs; on a phone, the whole card with its X.
 * `LargeView` is the one of the cards that are on it (with their status panel).
 */
export function LooseFrame({
	faces,
	face,
	toTheLeft: onLeft = false,
	onClose,
}: {
	faces: number;
	/** Paints a face filling its box; `contain`: uncropped (on a phone). */
	face: (i: number, contain: boolean) => React.ReactNode;
	toTheLeft?: boolean;
	onClose: () => void;
}) {
	const { t } = useLang();
	const widthSetting = useUi((s) => s.table.largeView);
	const { touch: isTouch } = useFormFactor();
	const mobile = useMobileTable();
	const sidePanel = useScreen((s) => s.panel !== null) && !mobile;
	useCloseOnOutsideTap(isTouch, onClose);
	if (mobile) {
		return (
			<TopLayer>
				<MobileEnlargedCard
					faces={faces}
					face={(i) => face(i, true)}
					toTheLeft={onLeft}
					onClose={onClose}
				/>
			</TopLayer>
		);
	}
	const width = isTouch ? enlargedWidth(widthSetting, window.innerHeight) : widthSetting;
	return (
		<TopLayer>
			<div
				className={cn(
					"pointer-events-none absolute top-14 flex gap-2",
					onLeft ? "left-3" : "right-3",
				)}
				style={sidePanel && !onLeft ? { right: PANEL_WIDTH + 20 } : undefined}
			>
				{Array.from({ length: faces }, (_, i) => (
					<div
						key={i}
						// With a finger, tapping it closes it without the tap passing to what is underneath.
						{...(isTouch
							? {
									"data-closes-enlarged": "",
									onPointerDown: (e: React.PointerEvent) => e.stopPropagation(),
									onClick: (e: React.MouseEvent) => {
										e.stopPropagation();
										onClose();
									},
								}
							: {})}
						className={cn(
							"overflow-hidden rounded-card shadow-2xl",
							isTouch && "pointer-events-auto",
						)}
						style={{ width, height: (width * 88) / 63 }}
					>
						{face(i, false)}
					</div>
				))}
				{isTouch && (
					<Button
						size="icon-sm"
						variant="secondary"
						onPointerDown={(e) => e.stopPropagation()}
						onClick={onClose}
						aria-label={t("Close")}
						data-closes-enlarged=""
						className="pointer-events-auto absolute -top-2 -left-2 !min-h-8 !min-w-8 rounded-full shadow-lg"
					>
						<Icon icon="lucide:x" className="size-4" />
					</Button>
				)}
			</div>
		</TopLayer>
	);
}

/** Stops reading it (it is about to be created: the button is disabled and would not say «leave»). */
export function closeLoose() {
	useScreen.getState().setLoose(null);
}

/** The large view of the loose card being pointed at (`useScreen`, `loose`). */
export function LooseView() {
	const loose = useScreen((s) => s.loose);
	if (loose === null) return null;
	const { card, toTheLeft } = loose;
	return (
		<LooseFrame
			faces={"faces" in card ? card.faces.length : 1}
			toTheLeft={toTheLeft}
			onClose={closeLoose}
			face={(i, contain) => {
				const fit = contain && "bg-transparent object-contain";
				if ("thumb" in card) {
					return (
						<img
							src={searchUrl(card.thumb)}
							alt={card.name}
							draggable={false}
							className={cn("size-full rounded-card bg-slate-900 object-cover", fit)}
						/>
					);
				}
				const image = card.faces[i];
				return (
					image && (
						<CardImage image={image} width={488} name={card.name} className={fit || undefined} />
					)
				);
			}}
		/>
	);
}

/**
 * The handlers to read large a card that is not on the table and that **does something when
 * tapped** (it creates the token): with the mouse, on hover, on the side away from the pointer;
 * with a finger, holding it (the click on release is discarded). If what is pointed at
 * disappears (the dialog closes), the view goes with it. `null`: nothing to read.
 */
export function useLooseEnlarge(card: LooseCard | null) {
	const key = card?.key;
	const show = (x: number) => {
		if (!card) return;
		// One at a time: whatever was being read on the table underneath.
		useTable.getState().setOver(null);
		useScreen.getState().setLoose({ card, toTheLeft: x > window.innerWidth / 2 });
	};
	const press = useLongPress((x) => {
		if (!card) return;
		show(x);
		swallowReleaseClick();
	});
	useEffect(
		() => () => {
			if (key !== undefined && useScreen.getState().loose?.card.key === key) closeLoose();
		},
		[key],
	);
	return {
		...press,
		// touch: holding it (`useLongPress`); entering and leaving are for the mouse.
		onPointerEnter: (e: PointerEvent) => {
			if (hasHover(e.pointerType)) show(e.clientX);
		},
		// touch: ditto; it closes with its X or tapping outside.
		onPointerLeave: (e: PointerEvent) => {
			if (hasHover(e.pointerType) && useScreen.getState().loose?.card.key === key) closeLoose();
		},
	};
}
