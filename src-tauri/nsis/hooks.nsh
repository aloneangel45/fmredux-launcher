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
