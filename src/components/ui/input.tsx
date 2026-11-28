import type * as React from "react";

import { cn } from "@/lib/utils";

/** The types in which running text is typed: there spelling is corrected. */
const TEXT_INPUT_TYPES = new Set([undefined, "text", "search"]);

/**
 * Spell checking on by default in text fields (Pablo, 2026-10-08; on Linux it is turned on
 * by `ventana.rs`, `corrector_de_linux`). Not on those that are not text (password, email,
 * URL, number, date…) nor on monospaced ones, which in JUDLEX are always codes (keys,
 * hashes, paths). A code field without `font-mono` (a tax ID, a reference) turns it off with
 * `spellCheck={false}`.
 */
function Input({ className, type, spellCheck, ...props }: React.ComponentProps<"input">) {
	const autoCorrect =
		spellCheck ?? (TEXT_INPUT_TYPES.has(type) && !/\bfont-mono\b/.test(className ?? ""));
	return (
		<input
			type={type}
			spellCheck={autoCorrect}
			data-slot="input"
			className={cn(
				"h-8 w-full min-w-0 rounded-md border border-input bg-transparent px-3 py-1 text-base shadow-xs transition-[color,box-shadow] outline-none selection:bg-primary selection:text-primary-foreground file:inline-flex file:h-7 file:border-0 file:bg-transparent file:text-sm file:font-medium file:text-foreground placeholder:text-muted-foreground disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 md:text-sm dark:bg-input/30",
				"focus-visible:border-ring focus-visible:ring-[1px] focus-visible:ring-ring/50",
				"aria-invalid:border-destructive aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40",
				className,
			)}
			{...props}
		/>
	);
}

export { Input };
