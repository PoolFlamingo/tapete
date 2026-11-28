import { useState } from "react";
import type { CardView } from "@/bindings/CardView";
import type { ImageRef } from "@/bindings/ImageRef";
import { Icon } from "@/components/icon";
import { type TableWidth, tableUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";

/** How long to wait before requesting again an image that did not arrive, in ms. */
const RETRY_MS = 4000;

/** The visible face of a card: its own, or the back if it is face down or unknown. */
export function visibleFace(c: CardView, showFaceDown = false): ImageRef {
	if (!c.origen || (c.bocaAbajo && !showFaceDown)) return c.dorso;
	return c.origen.caras[c.cara] ?? c.origen.caras[0] ?? c.dorso;
}

/** The app's card back, painted (it is not an image). */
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

/** The image of a face (or the generic back). */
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
	// The URL that could not be loaded: in its place, the back (never a gap).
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
		// Without `loading="lazy"`: in WebKitGTK it delays those in moving boxes. The
		// dark background keeps the card's shape while it arrives.
		<img
			src={url}
			alt={name ?? ""}
			draggable={false}
			decoding="async"
			onError={() => {
				setFailedUrl(url);
				// Over the network it may arrive later (the host did not have it yet): retried.
				window.setTimeout(() => setFailedUrl((f) => (f === url ? null : f)), RETRY_MS);
			}}
			className={cn("size-full rounded-carta bg-slate-900 object-cover select-none", className)}
		/>
	);
}
