import type { ComponentProps } from "react";
import { useLongPress } from "@/lib/long-press";

/**
 * Un contenedor que, con el dedo quieto 500 ms, hace lo que haría el clic
 * derecho (`alPulsar` recibe dónde). Donde se usa un `ContextMenu` de Radix
 * basta con él (ya lo hace, a 700 ms); esto es para todo lo demás.
 */
export function LongPress({
	alPulsar: onPress,
	ms,
	tolerancia: tolerance,
	children,
	...rest
}: Omit<ComponentProps<"div">, "onPointerDown" | "onPointerMove" | "onPointerUp"> & {
	alPulsar: (x: number, y: number) => void;
	ms?: number;
	tolerancia?: number;
}) {
	const handlers = useLongPress(onPress, { ms, tolerancia: tolerance });
	return (
		<div {...rest} {...handlers}>
			{children}
		</div>
	);
}
