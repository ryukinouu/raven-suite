; Additions to Tauri's NSIS installer (tauri.conf.json: bundle.windows.nsis.installerHooks).
;
; The per-user installer puts the hub in %LOCALAPPDATA%\Raven Suite, which is also where the hub
; keeps the apps it downloaded and its caches; its settings are in %APPDATA%\Raven Suite. Tauri's
; uninstaller removes the hub's own files and shortcut and its start-with-Windows entry.

!macro NSIS_HOOK_POSTUNINSTALL
  ; Not when an update runs the old uninstaller: the new hub keeps everything.
  ${If} $UpdateMode <> 1
    ; The apps' Start-menu shortcuts, which the hub made next to its own.
    Delete "$SMPROGRAMS\Raven Suite\*.lnk"
    RMDir "$SMPROGRAMS\Raven Suite"

    ; "Delete the application data": the downloaded apps, caches and settings. The apps' own
    ; settings and files (stories, screenshots) are theirs and stay.
    ${If} $DeleteAppDataCheckboxState = 1
      RMDir /r "$LOCALAPPDATA\Raven Suite\apps"
      RMDir /r "$LOCALAPPDATA\Raven Suite\cache"
      RMDir "$LOCALAPPDATA\Raven Suite"
      RMDir /r "$APPDATA\Raven Suite"
    ${EndIf}
  ${EndIf}
!macroend
