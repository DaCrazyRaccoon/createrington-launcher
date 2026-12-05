; An uninstall takes the shared game files (Java, the Minecraft client, the loaders) with it and keeps
; the instances, the settings and the logs. The launcher downloads the shared files again when it is
; installed anew.
;
; Nothing is removed when the launcher is only being replaced: an update, and an installer that
; uninstalls the version it finds first. That installer starts the uninstaller where it lies, so
; $EXEDIR is the install folder. An uninstall the player starts runs from a copy in the temp folder.
;
; The folder is renamed before it is deleted. A game that still runs has its jars open, which makes
; the rename fail, so that game keeps every file. And a removal that is cut short leaves no half of
; a shared folder for the launcher to read: what is left of it is removed by the next uninstall.

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
  ${AndIf} $EXEDIR != $INSTDIR
    SetShellVarContext current
    RMDir /r "$LOCALAPPDATA\${BUNDLEID}\shared.uninstalled"
    ClearErrors
    Rename "$LOCALAPPDATA\${BUNDLEID}\shared" "$LOCALAPPDATA\${BUNDLEID}\shared.uninstalled"
    ${IfNot} ${Errors}
      RMDir /r "$LOCALAPPDATA\${BUNDLEID}\shared.uninstalled"
    ${EndIf}
    ClearErrors
  ${EndIf}
!macroend
