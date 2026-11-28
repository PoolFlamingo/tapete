import { Icon } from "@/components/icon";
import { cn } from "@/lib/utils";

/**
 * **The Tapete logo**: the hand playing a card over the felt, like the app icon
 * (`src-tauri/icons/icono.svg`) and the web one. On screen the felt takes the primary colour
 * of the chosen theme (Pablo, 2026-11-10): with the factory green theme it is the icon's
 * green, and with an orange one, orange, so the logo does not clash with the rest. The
 * gradient darkens the primary downwards, like the icon's, and the card is nearly white with
 * a touch of the primary. The taskbar icon (and, on Linux, the menu and desktop one) follows
 * these same colours: `lib/live-icon.ts`.
 */
export function Logo({ className }: { className?: string }) {
	return (
		<span
			aria-hidden
			className={cn(
				"grid size-7 shrink-0 place-items-center rounded-[28%]",
				"text-[color-mix(in_oklab,var(--primary)_8%,white)]",
				"bg-[radial-gradient(120%_90%_at_50%_0%,color-mix(in_oklab,var(--primary)_80%,black)_0%,color-mix(in_oklab,var(--primary)_55%,black)_55%,color-mix(in_oklab,var(--primary)_35%,black)_100%)]",
				className,
			)}
		>
			<Icon icon="game-icons:card-play" className="size-[62%]" />
		</span>
	);
}
