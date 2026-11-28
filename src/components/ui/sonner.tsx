"use client";

import {
	CircleCheckIcon,
	InfoIcon,
	Loader2Icon,
	OctagonXIcon,
	TriangleAlertIcon,
} from "lucide-react";
import { Toaster as Sonner, type ToasterProps } from "sonner";
import { useTheme } from "@/components/theme-provider";

/**
 * Toast notifications.
 *
 * NOTE: the shadcn template reads the theme from `next-themes`, which this app does NOT
 * mount. The result was that the toast followed the SYSTEM theme instead of the app's
 * selector: with Windows in dark and the app in light, a greyish box came out that looked
 * like a stain. Here the theme already resolved by our ThemeProvider is used, which is the
 * only source of truth.
 */
const Toaster = ({ ...props }: ToasterProps) => {
	const { resolvedMode } = useTheme();

	return (
		<Sonner
			theme={resolvedMode}
			className="toaster group"
			// 🛑 A close button on EVERY toast (Pablo, 2026-10-02): those with long text take a while
			// to go and cover what is below. Sonner paints it by default on the outer corner and only on
			// mouse hover; here it goes inside, top right and always visible.
			closeButton
			toastOptions={{
				classNames: {
					// Room on the right so the X does not cover the text.
					toast: "!pr-9",
					closeButton:
						"!left-auto !right-2 !top-2 !transform-none !border-0 !bg-transparent !opacity-100 text-muted-foreground hover:!bg-muted hover:text-foreground",
				},
			}}
			icons={{
				success: <CircleCheckIcon className="size-4" />,
				info: <InfoIcon className="size-4" />,
				warning: <TriangleAlertIcon className="size-4" />,
				error: <OctagonXIcon className="size-4" />,
				loading: <Loader2Icon className="size-4 animate-spin" />,
			}}
			style={
				{
					"--normal-bg": "var(--popover)",
					"--normal-text": "var(--popover-foreground)",
					"--normal-border": "var(--border)",
					"--border-radius": "var(--radius)",
				} as React.CSSProperties
			}
			{...props}
		/>
	);
};

export { Toaster };
