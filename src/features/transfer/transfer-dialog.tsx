import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { useLang } from "@/components/language-provider";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ReceivePanel } from "./receive";
import { SendPanel } from "./send";
import { useTransferUi } from "./store";

/**
 * **Send / Receive**: pass decks to another device (the phone, a friend's computer) without an
 * account and without a server. The screen only paints what Rust reports (`transfer/`); closing it
 * cancels whatever was in progress.
 */
export function TransferDialog() {
	const { t } = useLang();
	const d = useTransferUi((s) => (s.dialogo?.tipo === "pasar" ? s.dialogo : null));
	const close = useTransferUi((s) => s.cerrar);
	return (
		<Dialog open={d !== null} onOpenChange={(o) => !o && close()}>
			{d && (
				<AdaptiveDialog className="text-xs sm:max-w-lg" cambiosSinGuardar={false}>
					<DialogHeader>
						<DialogTitle>{t("Transfer decks")}</DialogTitle>
						<DialogDescription className="text-xs">
							{t(
								"Between your devices or with a friend, wherever you are and with no account: data is end-to-end encrypted.",
							)}
						</DialogDescription>
					</DialogHeader>
					<Tabs defaultValue={d.pestana} className="flex min-h-0 flex-1 flex-col gap-3">
						<TabsList className="w-full">
							<TabsTrigger value="enviar" className="text-xs">
								{t("Send")}
							</TabsTrigger>
							<TabsTrigger value="recibir" className="text-xs">
								{t("Receive")}
							</TabsTrigger>
						</TabsList>
						<TabsContent value="enviar" className="flex min-h-0 flex-1 flex-col gap-3">
							<SendPanel idsIniciales={d.ids} onCerrar={close} />
						</TabsContent>
						<TabsContent value="recibir" className="flex min-h-0 flex-1 flex-col gap-3">
							<ReceivePanel onCerrar={close} />
						</TabsContent>
					</Tabs>
				</AdaptiveDialog>
			)}
		</Dialog>
	);
}
