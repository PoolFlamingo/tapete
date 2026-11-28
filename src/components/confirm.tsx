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
 * Una confirmación corta («¿Reemplazar las cartas?»). Quien la abre guarda el
 * estado; `onConfirmar` se llama al pulsar el botón principal y el diálogo se
 * cierra solo.
 *
 * Con `accionAlternativa` hay una tercera salida, la buena («Guardar y
 * continuar»): se pone a la derecha y es la que tiene el foco, y la acción
 * `accion` (la que tira lo hecho) se queda en medio. `onClick` devuelve si
 * salió bien: con `false` el diálogo sigue abierto (quien falló ya avisó) y
 * mientras trabaja no se puede pulsar nada ni cerrar.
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
						{t("Cancelar")}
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
