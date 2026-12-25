; Per-user Explorer target. Never write extension defaults or UserChoice.
!macro NSIS_HOOK_POSTINSTALL
  CreateShortCut "$SENDTO\Lumen Next.lnk" "$INSTDIR\lumen-next.exe"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$SENDTO\Lumen Next.lnk"
!macroend
