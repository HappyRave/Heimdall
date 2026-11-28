!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /T /IM polestar-sidecar.exe'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /T /IM polestar-sidecar.exe'
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Heimdall"
!macroend
