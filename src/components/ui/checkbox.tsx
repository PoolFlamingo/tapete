/**
 * The shadcn/ui checkbox.
 *
 * 🛑 It is built on the unified `radix-ui` package, which **is already installed**
 * (`package.json`), and not on the standalone `@radix-ui/react-checkbox`: the assistant's
 * environment does not install packages, and adding a new dependency would leave the project
 * unable to start on the Mac until someone ran `npm install`. It is the same route as
 * `switch.tsx` and the rest of the primitives in this folder.
 *
 * 🛑 And it is a checkbox, not a switch. A `Switch` says “this is how it stays configured”; a
 * checkbox says “this goes with what I am buying now”, and that is exactly what “repeat every
 * month” means inside a package card.
 */

import { Check } from "lucide-react";
import { Checkbox as CheckboxPrimitive } from "radix-ui";
import type * as React from "react";

import { cn } from "@/lib/utils";

function Checkbox({ className, ...props }: React.ComponentProps<typeof CheckboxPrimitive.Root>) {
	return (
		<CheckboxPrimitive.Root
			data-slot="checkbox"
			className={cn(
				"peer size-4 shrink-0 rounded-[4px] border border-input shadow-xs transition-shadow outline-none",
				"focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50",
				"disabled:cursor-not-allowed disabled:opacity-50",
				// 🛑 In dark too: the `dark:bg-input/30` below beat `bg-primary`, and a checked box looked
				// unchecked.
				"data-[state=checked]:border-primary data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground dark:data-[state=checked]:bg-primary",
				"aria-invalid:border-destructive aria-invalid:ring-destructive/20 dark:bg-input/30",
				className,
			)}
			{...props}
		>
			<CheckboxPrimitive.Indicator
				data-slot="checkbox-indicator"
				className="flex items-center justify-center text-current transition-none"
			>
				<Check className="size-3" />
			</CheckboxPrimitive.Indicator>
		</CheckboxPrimitive.Root>
	);
}

export { Checkbox };
