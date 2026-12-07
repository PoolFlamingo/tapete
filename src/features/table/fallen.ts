import { cn } from "@/lib/utils";

/**
 * **A fallen player's board** (screen only): gray and darker, so you can see who is out without a
 * sign. The state comes from the view (`PlayerView.eliminated`), not from an event: after undoing,
 * reconnecting or with animations off it looks the same. Only the change takes 600 ms, and only
 * if animations are on.
 */
export function fallenClasses(eliminated: boolean, calm: boolean): string {
	return cn(
		!calm && "transition-[filter] duration-[600ms] ease-out",
		eliminated && "[filter:grayscale(1)_brightness(0.6)]",
	);
}
