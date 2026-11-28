import { useState } from "react";
import type { CardView } from "@/bindings/CardView";
import type { ImageRef } from "@/bindings/ImageRef";
import { Icon } from "@/components/icon";
import { type TableWidth, tableUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";

/** Lo que se espera para volver a pedir una imagen que no llegó, en ms. */
const RETRY_MS = 4000;

/** La cara que se ve de una carta: la suya, o el dorso si está boca abajo o no se conoce. */
export function visibleFace(c: CardView, showFaceDown = false): ImageRef {
	if (!c.origen || (c.bocaAbajo && !showFaceDown)) return c.dorso;
	return c.origen.caras[c.cara] ?? c.origen.caras[0] ?? c.dorso;
}

/** El reverso de la app, pintado (no es una imagen). */
export function GenericCardBack({ className }: { className?: string }) {
	return (
		<div
			className={cn(
				"flex size-full items-center justify-center rounded-carta border border-white/10 bg-gradient-to-br from-slate-800 via-slate-900 to-black",
				className,
			)}
		>
			<Icon icon="lucide:layers" className="size-1/3 text-primary/70" />
		</div>
	);
}

/** La imagen de una cara (o el reverso genérico). */
export function CardImage({
	imagen: image,
	ancho: width,
	nombre: name,
	className,
}: {
	imagen: ImageRef;
	ancho: TableWidth;
	nombre?: string;
	className?: string;
}) {
	const url = tableUrl(image, width);
	// La URL que no se pudo cargar: en su lugar, el reverso (nunca un hueco).
	const [failedUrl, setFailedUrl] = useState<string | null>(null);
	if (!url || failedUrl === url) {
		return (
			<div className={cn("relative size-full", className)}>
				<GenericCardBack />
				{name && (
					<span className="absolute inset-x-1 top-1 line-clamp-2 rounded bg-black/60 px-1 text-center text-[9px] text-white">
						{name}
					</span>
				)}
			</div>
		);
	}
	return (
		// Sin `loading="lazy"`: en WebKitGTK retrasa las de cajas que se mueven. El
		// fondo oscuro guarda la forma de la carta mientras llega.
		<img
			src={url}
			alt={name ?? ""}
			draggable={false}
			decoding="async"
			onError={() => {
				setFailedUrl(url);
				// En red puede llegar más tarde (el anfitrión aún no la tenía): se reintenta.
				window.setTimeout(() => setFailedUrl((f) => (f === url ? null : f)), RETRY_MS);
			}}
			className={cn("size-full rounded-carta bg-slate-900 object-cover select-none", className)}
		/>
	);
}
