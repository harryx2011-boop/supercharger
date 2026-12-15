; Supercharger installer hooks (plan 2026-11-07 step 7, threat model R15).
; Only C:\Program Files\Supercharger is allowed: the app elevates the CLI beside it through
; UAC, so a user-writable folder would let any process plant an exe that runs as admin.
; The bundled service and CLI land in $INSTDIR\bin; `install` copies them up into
; $INSTDIR and registers the service from there (crates/service/src/install.rs).

!macro NSIS_HOOK_PREINSTALL
  StrCmp $INSTDIR "$PROGRAMFILES64\Supercharger" +3
    MessageBox MB_ICONSTOP "Supercharger installs only to $PROGRAMFILES64\Supercharger, so its admin tools stay in a folder only admins can change."
    Abort
  ; The product was called Supercharge before 2026-11-07: remove that install (and its service) first.
  IfFileExists "$PROGRAMFILES64\Supercharge\uninstall.exe" 0 +4
    ExecWait '"$PROGRAMFILES64\Supercharge\uninstall.exe" /S _?=$PROGRAMFILES64\Supercharge'
    Delete "$PROGRAMFILES64\Supercharge\uninstall.exe"
    RMDir "$PROGRAMFILES64\Supercharge"
  ; An older Supercharger runs the service from $INSTDIR; Windows will not overwrite a running exe.
  IfFileExists "$INSTDIR\supercharge-service.exe" 0 +2
    ExecWait '"$INSTDIR\supercharge-service.exe" uninstall'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\bin\supercharge-service.exe" install' $0
  StrCmp $0 "0" +2
    MessageBox MB_ICONEXCLAMATION "Supercharger installed, but its background service did not start (code $0). Memory cleaning and GPU changes need it."
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Run the bin copy so the root copies it removes are not the running exe.
  ExecWait '"$INSTDIR\bin\supercharge-service.exe" uninstall'
!macroend
