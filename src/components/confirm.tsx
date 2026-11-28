import { type ReactNode, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";

/**
 * A short confirmation (“Replace the cards?”). Whoever opens it keeps the state;
 * `onConfirmar` is called when the main button is pressed and the dialog closes by itself.
 *
 * With `accionAlternativa` there is a third way out, the good one (“Save and continue”): it
 * goes on the right and has the focus, and the `accion` action (the one that throws away
 * what was done) stays in the middle. `onClick` returns whether it went well: with `false`
 * the dialog stays open (whoever failed has already reported it), and while it is working
 * nothing can be pressed or closed.
 */
export function ConfirmDialog({
	abierto: isOpen,
	onCerrar: onClose,
	titulo: title,
	descripcion: description,
	accion: submitAction,
	destructiva: destructive,
	onConfirmar: onConfirm,
	accionAlternativa: alternativeAction,
	children,
}: {
	abierto: boolean;
	onCerrar: () => void;
	titulo: string;
	descripcion?: ReactNode;
	accion: string;
	destructiva?: boolean;
	onConfirmar: () => void;
	accionAlternativa?: { texto: string; onClick: () => Promise<boolean> | boolean };
	children?: ReactNode;
}) {
	const { t } = useLang();
	const [busy, setBusy] = useState(false);
	const runAlternative = async () => {
		if (!alternativeAction || busy) return;
		setBusy(true);
		try {
			if (await alternativeAction.onClick()) onClose();
		} finally {
			setBusy(false);
		}
	};
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && !busy && onClose()}>
			<DialogContent className="sm:max-w-md" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{title}</DialogTitle>
					{description && <DialogDescription>{description}</DialogDescription>}
				</DialogHeader>
				{children}
				<DialogFooter>
					<Button variant="outline" size="sm" onClick={onClose} disabled={busy}>
						{t("Cancel")}
					</Button>
					<Button
						size="sm"
						variant={destructive ? "destructive" : alternativeAction ? "outline" : "default"}
						autoFocus={!alternativeAction}
						disabled={busy}
						onClick={() => {
							onClose();
							onConfirm();
						}}
					>
						{submitAction}
					</Button>
					{alternativeAction && (
						<Button size="sm" autoFocus disabled={busy} onClick={() => void runAlternative()}>
							{busy && <Icon icon="lucide:loader-2" className="animate-spin" />}
							{alternativeAction.texto}
						</Button>
					)}
				</DialogFooter>
			</DialogContent>
		</Dialog>
	);
}
