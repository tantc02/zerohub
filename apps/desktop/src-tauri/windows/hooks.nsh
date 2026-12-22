!include LogicLib.nsh

; Removes the service. Its networks stay in ProgramData.
!macro ZEROHUB_REMOVE_HELPER
  ${If} ${FileExists} "$INSTDIR\zerohub-helper.exe"
    nsExec::Exec '"$INSTDIR\zerohub-helper.exe" uninstall'
    Pop $0
  ${EndIf}
!macroend

; The service runs from the install directory, so it has to stop before files are replaced.
; The app offers to install the new one when it starts.
!macro NSIS_HOOK_PREINSTALL
  !insertmacro ZEROHUB_REMOVE_HELPER
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro ZEROHUB_REMOVE_HELPER
!macroend
