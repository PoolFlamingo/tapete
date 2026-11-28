import { useEffect, useState } from "react";
import type { ArtFraming } from "@/bindings/ArtFraming";
import type { LayerInfo } from "@/bindings/LayerInfo";
import { cn } from "@/lib/utils";
import { artGeometry, CARD_MM, coversHole, isSideways, unrotatedHole } from "./framing";

/**
 * The card assembled on screen while the art is being moved: black background, the art in its slot
 * (moved with CSS, instantly) and on top the card without art, which Rust paints only once
 * (`design_overlay`). Always mounted when there is a layer, so that both images are loaded before
 * they are needed; `visible` decides whether it shows. On rotated pieces (the bottom half of an
 * Aftermath card, split cards) the art goes in an unrotated box, the size of the sideways slot,
 * which is rotated as a whole.
 */
export function LiveArt({
	capa: layer,
	urlCapa: layerUrl,
	urlArte: artUrl,
	framing,
	visible,
	onLista: onReady,
}: {
	capa: LayerInfo;
	urlCapa: string;
	urlArte: string;
	framing: ArtFraming;
	visible: boolean;
	/** Both images loaded (or no longer). */
	onLista: (list: boolean) => void;
}) {
	// Natural size of the art and which URL is loaded for each one.
	const [art, setArt] = useState<{ url: string; w: number; h: number } | null>(null);
	const [loadedLayer, setLoadedLayer] = useState<string | null>(null);
	const list = art?.url === artUrl && loadedLayer === layerUrl;
	useEffect(() => onReady(list), [list, onReady]);

	const [x, y, w, h] = layer.arte;
	const angle = layer.giro ?? 0;
	// Rotated, the fade extension does not go downwards (Rust does not give it).
	const extension = angle ? 0 : layer.extension;
	// The slot in millimeters of the 63 × 88 card (the ratio is what counts), as the art sees it.
	const sin = unrotatedHole(layer.arte, angle);
	const g = art ? artGeometry(framing, art.w, art.h, sin.w, sin.h) : null;
	// The unrotated box, in % of the slot, centered on it.
	const bounds = isSideways(angle)
		? {
				w: ((h * CARD_MM.h) / (w * CARD_MM.w)) * 100,
				h: ((w * CARD_MM.w) / (h * CARD_MM.h)) * 100,
			}
		: { w: 100, h: 100 };
	return (
		<div
			aria-hidden
			className={cn(
				"pointer-events-none absolute inset-0 overflow-hidden bg-black shadow-lg",
				!(visible && list) && "invisible",
			)}
			style={{ borderRadius: `${layer.radio[0] * 100}% / ${layer.radio[1] * 100}%` }}
		>
			{/* The crop reaches the end of the fade extension; inside, the usual slot (the framing
			    calculation is its own). */}
			<div
				className="absolute overflow-hidden"
				style={{
					left: `${x * 100}%`,
					top: `${y * 100}%`,
					width: `${w * 100}%`,
					height: `${(h + extension) * 100}%`,
				}}
			>
				{/* If the image does not cover the slot (zoom below 1), what is missing gets the color
				    of its edge (Rust stretches and blurs the edges; while it moves, their color is
				    enough). */}
				{!coversHole(framing) && (
					<div
						className="absolute inset-0"
						style={{ backgroundColor: `rgb(${layer.fondo.join(",")})` }}
					/>
				)}
				<div
					className="absolute"
					style={{
						width: `${bounds.w}%`,
						height: `${(bounds.h * h) / (h + extension)}%`,
						left: `${(100 - bounds.w) / 2}%`,
						top: `${((100 - bounds.h) / 2) * (h / (h + extension))}%`,
						transform: angle ? `rotate(${angle}deg)` : undefined,
					}}
				>
					<img
						src={artUrl}
						alt=""
						draggable={false}
						onLoad={(e) => {
							const i = e.currentTarget;
							setArt({ url: artUrl, w: i.naturalWidth, h: i.naturalHeight });
						}}
						className="absolute top-0 left-0 max-w-none will-change-transform"
						style={
							g
								? {
										width: `${g.ancho}%`,
										height: `${g.alto}%`,
										transform: `translate(${g.tx}%, ${g.ty}%) rotate(${g.giro}deg)`,
									}
								: { visibility: "hidden" }
						}
					/>
				</div>
			</div>
			<img
				src={layerUrl}
				alt=""
				draggable={false}
				onLoad={() => setLoadedLayer(layerUrl)}
				className="absolute inset-0 size-full"
			/>
		</div>
	);
}
