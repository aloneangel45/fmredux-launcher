!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ; Real user-initiated uninstall (skipped automatically during launcher updates):
    ; Cleanly unmounts all FMRedux VFS mod links/junctions and removes FMReduxLibrary.
    nsExec::ExecToLog '"$INSTDIR\FMReduxLauncher.exe" --uninstall-cleanup'
  ${EndIf}
!macroend
