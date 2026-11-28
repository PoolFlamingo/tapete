import { useEffect } from "react";
import { useTheme } from "@/components/theme-provider";

/**
 * Mounts the SmoothScroll from base/web (Balazs Galambosi) according to the Appearance →
 * “Smooth scroll” switch. No Lenis.
 */
export function SmoothScrollClient() {
	const { smoothScroll } = useTheme();

	useEffect(() => {
		if (!smoothScroll) return;
		let cancelled = false;
		void import("@/lib/SmoothScroll").then(({ SmoothScroll }) => {
			if (cancelled) return;
			SmoothScroll.init();
		});
		return () => {
			cancelled = true;
			void import("@/lib/SmoothScroll").then(({ SmoothScroll }) => {
				SmoothScroll.destroy();
			});
		};
	}, [smoothScroll]);

	return null;
}
