import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { useTransferUi } from "./store";

/** “Send / Receive” in the library bar (on mobile, only the icon). */
export function TransferButton() {
	const { t } = useLang();
	const mobile = useFormFactor().size === "phone";
	return (
		<Button
			size={mobile ? "icon-sm" : "sm"}
			variant="outline"
			onClick={() => useTransferUi.getState().openTransfer()}
			aria-label={t("Send / Receive")}
		>
			<Icon icon="lucide:arrow-left-right" />
			{!mobile && t("Send / Receive")}
		</Button>
	);
}
