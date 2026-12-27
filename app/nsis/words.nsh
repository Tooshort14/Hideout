; What the installer says, in the app's own words. The usual text tells people to close all their programs first, and
; that isn't needed.
!define MUI_WELCOMEPAGE_TITLE "Hideout"
!define MUI_WELCOMEPAGE_TEXT "Loot, prices, builds and minigames for Torchlight: Infinite, made for a group of friends.$\r$\n$\r$\nIt only reads: the game's log, the lists the game saves, and the screen if you turn the minigame helpers on. It never clicks or changes anything in the game.$\r$\n$\r$\nClick Next to put it on this PC."
!define MUI_FINISHPAGE_TITLE "Hideout is ready"
!define MUI_FINISHPAGE_TEXT "It opens on Setup, where three steps get it going."

; When it's on this PC already there's nothing to ask. The new one goes right over it, and opens.
!define MUI_CUSTOMFUNCTION_GUIINIT OverTheOldOne
!macro NSIS_HOOK_POSTINSTALL
  ${If} $Again = 1
    Exec '"$INSTDIR\${MAINBINARYNAME}.exe"'
  ${EndIf}
!macroend
