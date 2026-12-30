!define FMRX_UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\FMRedux Launcher"
!define MUI_CUSTOMFUNCTION_GUIINIT FMReduxOnGuiInit
!define MUI_CUSTOMFUNCTION_ABORT FMReduxOnUserAbort

Function FMReduxOnGuiInit
  ; Always perform an in-place upgrade when any prior version is present.
  ; Temporarily stashing UninstallString skips Tauri's PageReinstall dialog so
  ; legacy v0.1.3-v0.1.6 uninstall.exe binaries can NEVER run and wipe FMReduxLibrary.
  ; RestorePreviousInstallLocation already executed during .onInit using Software\FMRedux\FMRedux Launcher.
  ReadRegStr $R0 HKCU "${FMRX_UNINST_KEY}" "DisplayVersion"
  ${If} $R0 != ""
    ReadRegStr $R1 HKCU "${FMRX_UNINST_KEY}" "UninstallString"
    ${If} $R1 != ""
      WriteRegStr HKCU "${FMRX_UNINST_KEY}" "FMReduxSavedUninstallString" "$R1"
      DeleteRegValue HKCU "${FMRX_UNINST_KEY}" "UninstallString"
      DeleteRegValue HKCU "${FMRX_UNINST_KEY}" ""
    ${EndIf}
  ${EndIf}
FunctionEnd

Function FMReduxOnUserAbort
  ReadRegStr $R1 HKCU "${FMRX_UNINST_KEY}" "FMReduxSavedUninstallString"
  ${If} $R1 != ""
    WriteRegStr HKCU "${FMRX_UNINST_KEY}" "UninstallString" "$R1"
    DeleteRegValue HKCU "${FMRX_UNINST_KEY}" "FMReduxSavedUninstallString"
  ${EndIf}
FunctionEnd

!macro NSIS_HOOK_POSTINSTALL
  DeleteRegValue HKCU "${FMRX_UNINST_KEY}" "FMReduxSavedUninstallString"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ; Never wipe FMReduxLibrary silently — if the user manually runs a newer setup.exe
    ; over an existing install, $UpdateMode may still be 0.
    ; Default button is NO (MB_DEFBUTTON2) and silent default is IDNO (/SD IDNO).
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Kurulu FMRedux modlarını ve FMReduxLibrary klasörünü de kaldırmak istiyor musunuz?$\r$\n$\r$\n(Eğer sadece güncelleme yapıyorsanız HAYIR seçin.)" /SD IDNO IDNO skip_fmredux_cleanup
    nsExec::ExecToLog '"$INSTDIR\FMReduxLauncher.exe" --uninstall-cleanup'
    skip_fmredux_cleanup:
  ${EndIf}
!macroend
