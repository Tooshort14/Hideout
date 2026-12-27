; Everything the installer says beyond its first and last page, in the app's own words. Made from Tauri's English.nsh: it
; has to hold every line of that one, and {{product_name}} is filled in by the installer.
LangString addOrReinstall ${LANG_ENGLISH} "Install it again, and keep everything in it"
LangString alreadyInstalled ${LANG_ENGLISH} "Already on this PC"
LangString alreadyInstalledLong ${LANG_ENGLISH} "This version of ${PRODUCTNAME} is on this PC already."
LangString appRunning ${LANG_ENGLISH} "{{product_name}} is open. Close it, then try again."
LangString noPermissionToCloseApp ${LANG_ENGLISH} "Windows doesn't let the installer close {{product_name}}. Close it yourself, then try again."
LangString appRunningOkKill ${LANG_ENGLISH} "{{product_name}} is open.$\nClick OK to close it and go on."
LangString chooseMaintenanceOption ${LANG_ENGLISH} "What would you like to do?"
LangString chooseHowToInstall ${LANG_ENGLISH} "What would you like to do?"
LangString createDesktop ${LANG_ENGLISH} "Put a shortcut on the desktop"
LangString dontUninstall ${LANG_ENGLISH} "Install right over it (quickest)"
LangString dontUninstallDowngrade ${LANG_ENGLISH} "Install right over it (not possible with an older version)"
LangString failedToKillApp ${LANG_ENGLISH} "{{product_name}} didn't close. Close it yourself, then try again."
LangString installingWebview2 ${LANG_ENGLISH} "Installing WebView2, the part of Windows that shows the app's pages..."
LangString newerVersionInstalled ${LANG_ENGLISH} "A newer ${PRODUCTNAME} is on this PC already. It's best to keep that one: just close this window."
LangString older ${LANG_ENGLISH} "older"
LangString olderOrUnknownVersionInstalled ${LANG_ENGLISH} "Another version of ${PRODUCTNAME} is on this PC. Both ways keep everything you have in it."
LangString silentDowngrades ${LANG_ENGLISH} "A newer version is on this PC already. Start this installer without the silent switch to put the older one on.$\n"
LangString unableToUninstall ${LANG_ENGLISH} "The old version couldn't be taken off. Close it if it's open, then try again."
LangString uninstallApp ${LANG_ENGLISH} "Take ${PRODUCTNAME} off this PC"
LangString uninstallBeforeInstalling ${LANG_ENGLISH} "Take the old one off first"
LangString unknown ${LANG_ENGLISH} "unknown"
LangString webview2AbortError ${LANG_ENGLISH} "WebView2, the part of Windows that shows the app's pages, couldn't be installed. Check your internet and start this installer again."
LangString webview2DownloadError ${LANG_ENGLISH} "Downloading WebView2 didn't work: $Webview2DownloadResult"
LangString webview2DownloadSuccess ${LANG_ENGLISH} "WebView2 is downloaded"
LangString webview2Downloading ${LANG_ENGLISH} "Downloading WebView2, the part of Windows that shows the app's pages..."
LangString webview2InstallError ${LANG_ENGLISH} "Installing WebView2 didn't work: exit code $Webview2InstallExitCode"
LangString webview2InstallSuccess ${LANG_ENGLISH} "WebView2 is installed"
LangString deleteAppData ${LANG_ENGLISH} "Also delete your nights, builds and settings"

; Belongs to `words.nsh`, which comes too early for these variables.
Var Again
Function OverTheOldOne
  ${If} $PassiveMode <> 1
    ReadRegStr $R0 SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $R0 != ""
      nsis_tauri_utils::SemverCompare "${VERSION}" $R0
      Pop $R1
      ; An older one over a newer one is still a question.
      ${If} $R1 <> -1
        StrCpy $PassiveMode 1
        StrCpy $UpdateMode 1
        StrCpy $Again 1
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd
