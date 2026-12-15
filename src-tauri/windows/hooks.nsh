; Windows installer (NSIS) hooks, `bundle.windows.nsis.installerHooks`.
;
; With 4.0.0 the app goes from "Proxy Builder" to "Tapete". The install folder
; and the "Uninstall" entry come from `productName`, so without this both apps
; would stay installed. Before copying anything, the old one is silently
; uninstalled if present:
;
; - In PREINSTALL and not later: its uninstaller deletes the registry entries of
;   the links (`proxybuilder://`, `tapete://`), and the new one writes them after.
; - `/S` (silent): the "Delete the data" checkbox does not show up and stays
;   unchecked; the data (`%APPDATA%\com.estigio.proxybuilder`) belongs to both,
;   because it comes from the `identifier`, which does not change. Without
;   `/UPDATE`, so that it also removes its shortcuts with the old name.
; - `_?=` runs it in place so that it can be waited for; that is why
;   `uninstall.exe` and the folder are deleted by hand afterwards.
; - The keys are those of the Tauri template in `currentUser` mode (the default):
;   `Software\<manufacturer>\<productName>` holds the folder, and the
;   manufacturer comes from the `identifier` (`estigio`).

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $R9 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Proxy Builder" "UninstallString"
  ${If} $R9 != ""
    ReadRegStr $R8 HKCU "Software\estigio\Proxy Builder" ""
    ${If} $R8 != ""
    ${AndIf} $R8 != $INSTDIR
    ${AndIf} ${FileExists} "$R8\uninstall.exe"
      DetailPrint "Removing Proxy Builder (it is now called Tapete)…"
      ExecWait '"$R8\uninstall.exe" /S _?=$R8'
      Delete "$R8\uninstall.exe"
      RMDir "$R8"
    ${EndIf}
  ${EndIf}
!macroend

; Up to 4.2 the program was `proxy-builder.exe`. The Tauri template deletes it and corrects the
; Start menu and desktop shortcuts, but not the one pinned to the taskbar, which would open nothing.
!macro NSIS_HOOK_POSTINSTALL
  StrCpy $R9 "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\${PRODUCTNAME}.lnk"
  ${If} ${FileExists} "$R9"
    !insertmacro IsShortcutTarget "$R9" "$INSTDIR\proxy-builder.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro SetShortcutTarget "$R9" "$INSTDIR\${MAINBINARYNAME}.exe"
    ${EndIf}
  ${EndIf}
!macroend
