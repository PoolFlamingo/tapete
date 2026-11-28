import type { ReactNode } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { cn } from "@/lib/utils";

/**
 * The “ⓘ” that opens a `Popover` on tap: where a `Tooltip` carries real information (an
 * explanation, a warning), because the Radix one does not appear with a finger. Shown only
 * on touch (`[data-tactil]`).
 */
export function TouchHelp({ children, className }: { children: ReactNode; className?: string }) {
	const { t } = useLang();
	return (
		<Popover>
			<PopoverTrigger
				type="button"
				aria-label={t("Help")}
				className={cn(
					"hidden size-6 shrink-0 items-center justify-center rounded-full text-muted-foreground [[data-tactil]_&]:inline-flex",
					className,
				)}
			>
				<Icon icon="lucide:info" className="size-4" />
			</PopoverTrigger>
			<PopoverContent className="w-64 text-xs">{children}</PopoverContent>
		</Popover>
	);
}
