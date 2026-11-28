import { useFormFactor } from "@/lib/form-factor";

/**
 * **Is it a phone's table?** A phone, upright or sideways (914 × 411 dp):
 * `useFormFactor` already says so by the short side (`form-factor.ts`,
 * `sw600dp` rule). On the table it means one board at a time, the seat bar, the
 * hand and life full screen, and dialogs full screen too.
 */
export function useMobileTable(): boolean {
	return useFormFactor().tamano === "movil";
}
