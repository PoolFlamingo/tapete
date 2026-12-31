import type { CardView } from "@/bindings/CardView";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { counterName } from "../counters";
import { creatureIcon } from "./creatures";

/** The frame of each colour (none: an artifact). Whole classes for Tailwind. */
const FRAMES: Record<string, string> = {
	W: "from-amber-100 via-stone-300 to-stone-500 text-stone-900",
	U: "from-sky-300 via-sky-600 to-blue-900 text-white",
	B: "from-zinc-500 via-zinc-700 to-black text-white",
	R: "from-orange-300 via-red-600 to-red-950 text-white",
	G: "from-lime-300 via-green-600 to-emerald-950 text-white",
	none: "from-slate-300 via-slate-400 to-slate-600 text-slate-950",
};

/**
 * **A creature of a ghost, painted** (they have no image and nothing is downloaded for them): its
 * name, its type as a drawing, its keyword and its power and toughness. Everything is measured in
 * fractions of the card, so it is the same card small on the table and large when read.
 */
export function GhostFace({ c, className }: { c: CardView; className?: string }) {
	const { t } = useLang();
	const info = c.origin?.info;
	const traits = info?.combatTraits?.[0] ?? [];
	const frame = FRAMES[info?.colors[0] ?? "none"] ?? FRAMES.none;
	return (
		<div
			className={cn(
				"@container relative size-full overflow-hidden rounded-card border border-black/70 bg-gradient-to-b select-none",
				frame,
				className,
			)}
		>
			<div className="absolute inset-x-[5cqw] top-[5cqw] truncate rounded-[3cqw] bg-white/85 px-[4cqw] text-[length:12cqw] leading-[17cqw] font-bold text-slate-900">
				{c.origin?.name}
			</div>
			<Icon
				icon={creatureIcon(info?.kind)}
				className="absolute top-[25cqw] left-1/2 size-[56cqw] -translate-x-1/2 opacity-80 drop-shadow"
			/>
			{(traits.length > 0 || (info?.mana?.length ?? 0) > 0) && (
				<div className="absolute inset-x-[5cqw] top-[83cqw] @max-[44px]:hidden truncate rounded-[3cqw] bg-black/60 px-[2cqw] text-center text-[length:10cqw] leading-[15cqw] font-medium text-white">
					{traits.length > 0
						? traits.map((x) => counterName(x, t)).join(" · ")
						: t("Makes mana##creature")}
				</div>
			)}
			{/* On the battlefield the badge says it, with whatever changes it. */}
			<div
				className={cn(
					"absolute right-[4cqw] bottom-[4cqw] rounded-[4cqw] bg-black/70 px-[6cqw] text-[length:17cqw] leading-[21cqw] font-extrabold text-white tabular-nums",
					c.zone.zone === "battlefield" && "@max-[190px]:hidden",
				)}
			>
				{info?.power}/{info?.toughness}
			</div>
		</div>
	);
}
