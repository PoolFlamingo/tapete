import { cn } from "@/lib/utils";
import { reaches, vignetteMask, WHOLE } from "./playmat-look";

/**
 * The image of a playmat with its blur limited to its radius (`playmat-look.ts`). Covering
 * everything it is a single blurred image, as always; with a smaller radius, the sharp image
 * underneath and a blurred copy on top that only shows towards the edges. Both are enlarged the
 * same (the blur would leave a light rim at the edges), so that they match where they meet.
 */
export function PlaymatPicture({
	src,
	blur,
	blurRadius,
	className,
	onLoad,
}: {
	src: string;
	/** In px, already at the scale it is painted. */
	blur: number;
	blurRadius: number;
	className?: string;
	onLoad?: () => void;
}) {
	const blurred = blur > 0 && reaches(blurRadius);
	const partial = blurred && blurRadius < WHOLE;
	const base = cn("absolute inset-0 size-full object-cover", className);
	const scale = blurred ? "1.05" : undefined;
	return (
		<>
			<img
				src={src}
				alt=""
				decoding="async"
				onLoad={onLoad}
				className={base}
				style={{ scale, filter: blurred && !partial ? `blur(${blur}px)` : undefined }}
				draggable={false}
			/>
			{partial && (
				<img
					src={src}
					alt=""
					decoding="async"
					className={base}
					style={{ scale, filter: `blur(${blur}px)`, ...vignetteMask(blurRadius) }}
					draggable={false}
				/>
			)}
		</>
	);
}

/** The veil that darkens the playmat, limited to its radius. */
export function PlaymatVeil({ opacity, radius }: { opacity: number; radius: number }) {
	if (opacity <= 0 || !reaches(radius)) return null;
	return <div className="absolute inset-0 bg-black" style={{ opacity, ...vignetteMask(radius) }} />;
}
