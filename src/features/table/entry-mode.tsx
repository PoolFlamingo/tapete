import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import type { EntryMode } from "@/stores/ui-store";

/**
 * **How it is going to be played** (Pablo, 2026-12-31), at the top of the panel of «Play»: solo, local
 * or online. What is below depends on it: only what that mode uses, with a single button to start.
 */
export function ModeTabs({
	mode,
	onChange,
}: {
	mode: EntryMode;
	onChange: (m: EntryMode) => void;
}) {
	const { t } = useLang();
	const modes: { value: EntryMode; label: string; icon: string; anchor?: string }[] = [
		{ value: "solo", label: t("Solo"), icon: "game-icons:meeple", anchor: "table-solo" },
		{ value: "local", label: t("Local##mode"), icon: "game-icons:meeple-group" },
		{
			value: "online",
			label: t("Online##mode"),
			icon: "ph:globe-hemisphere-west-bold",
			anchor: "table-net",
		},
	];
	return (
		<ToggleGroup
			type="single"
			variant="outline"
			value={mode}
			onValueChange={(v) => v && onChange(v as EntryMode)}
			aria-label={t("Game mode")}
			className="w-full shrink-0"
		>
			{modes.map((m) => (
				<ToggleGroupItem
					key={m.value}
					value={m.value}
					data-tutorial={m.anchor}
					className="h-9 min-w-0 flex-1 gap-1.5 px-1.5 text-xs [[data-touch]_&]:h-10"
				>
					<Icon icon={m.icon} className="size-4 shrink-0" />
					<span className="truncate">{m.label}</span>
				</ToggleGroupItem>
			))}
		</ToggleGroup>
	);
}
