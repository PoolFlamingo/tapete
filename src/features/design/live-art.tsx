import { useEffect, useState } from "react";
import type { ArtFraming } from "@/bindings/ArtFraming";
import type { LayerInfo } from "@/bindings/LayerInfo";
import { cn } from "@/lib/utils";
import { artGeometry, CARD_MM, coversHole, isSideways, unrotatedHole } from "./framing";

/**
 * La carta montada en la pantalla mientras se mueve la ilustración: fondo
 * negro, la ilustración en su hueco (movida con CSS, al instante) y encima
 * la carta sin ilustración que pinta Rust una sola vez (`design_overlay`).
 * Siempre montada cuando hay capa, para que las dos imágenes estén cargadas
 * antes de hacer falta; `visible` decide si se ve. En las piezas giradas
 * (la mitad de abajo de una Secuela, las partidas) la ilustración va en una
 * caja sin girar, del tamaño del hueco tumbado, que se gira entera.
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
	/** Las dos imágenes cargadas (o ya no). */
	onLista: (list: boolean) => void;
}) {
	// Medida natural de la ilustración y qué URL está cargada de cada una.
	const [art, setArt] = useState<{ url: string; w: number; h: number } | null>(null);
	const [loadedLayer, setLoadedLayer] = useState<string | null>(null);
	const list = art?.url === artUrl && loadedLayer === layerUrl;
	useEffect(() => onReady(list), [list, onReady]);

	const [x, y, w, h] = layer.arte;
	const angle = layer.giro ?? 0;
	// Girada, la extensión del difuminado no va hacia abajo (Rust no la da).
	const extension = angle ? 0 : layer.extension;
	// El hueco en milímetros de la carta de 63 × 88 (la proporción es lo que
	// cuenta), tal como lo ve la ilustración.
	const sin = unrotatedHole(layer.arte, angle);
	const g = art ? artGeometry(framing, art.w, art.h, sin.w, sin.h) : null;
	// La caja sin girar, en % del hueco, centrada en él.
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
			{/* El recorte llega hasta el final de la extensión del difuminado;
			    dentro, el hueco de siempre (la cuenta del encuadre es la suya). */}
			<div
				className="absolute overflow-hidden"
				style={{
					left: `${x * 100}%`,
					top: `${y * 100}%`,
					width: `${w * 100}%`,
					height: `${(h + extension) * 100}%`,
				}}
			>
				{/* Si la imagen no cubre el hueco (zoom por debajo de 1), lo que
				    falta, del color de su borde (Rust alarga los bordes y los
				    desenfoca; mientras se mueve, basta con su color). */}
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
