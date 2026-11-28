import type { ComponentProps } from "react";
import { useLongPress } from "@/lib/long-press";

/**
 * A container that, with the finger held still for 500 ms, does what a right click would
 * (`alPulsar` receives where). Where a Radix `ContextMenu` is used, that is enough (it
 * already does this, at 700 ms); this is for everything else.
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
