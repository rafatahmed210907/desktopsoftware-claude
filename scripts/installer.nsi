; Windows All-in-One Utility - per-user setup wizard.
;
; Built by scripts/package-release.ps1:
;   makensis /DVERSION=1.2.3 /DSOURCE_EXE=...\app.exe /DUPDATER_EXE=...\utility-updater.exe /DWIDGETS_EXE=...\smooth.exe /DUNINSTALLER_EXE=...\utility-uninstaller.exe /DROOT=<repo> /DOUT_FILE=...\setup.exe installer.nsi
;
; - Installs per user (no admin) to %LOCALAPPDATA%\Programs\WindowsAllInOneUtility.
; - Finish page: Launch now, Create a desktop shortcut, Start with Windows.
; - Registers in Settings > Apps with version, size and uninstaller.
; - Silent mode for the in-app updater: setup.exe /S /RELAUNCH upgrades in
;   place, keeps the user's choices and restarts the app.
; - With /DSMALL it has no programs inside. It is part of a small update:
;   Utility Updater builds the programs and puts them beside it.

Unicode true
SetCompressor /SOLID lzma

!ifndef VERSION
  !error "Pass /DVERSION=x.y.z"
!endif
; Windows wants numbers only in the file version: 1.6.2 for 1.6.2-beta.1.
!ifndef VERSION_NUMBERS
  !define VERSION_NUMBERS "${VERSION}"
!endif
!ifndef SOURCE_EXE
  !error "Pass /DSOURCE_EXE=path\to\windows-all-in-one-utility.exe"
!endif
!ifndef UPDATER_EXE
  !error "Pass /DUPDATER_EXE=path\to\utility-updater.exe"
!endif
!ifndef WIDGETS_EXE
  !error "Pass /DWIDGETS_EXE=path\to\vendor\smooth\target\release\smooth.exe"
!endif
!ifndef UNINSTALLER_EXE
  !error "Pass /DUNINSTALLER_EXE=path\to\utility-uninstaller.exe"
!endif
!ifndef ROOT
  !error "Pass /DROOT=path\to\repository"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "windows-all-in-one-utility-${VERSION}-setup.exe"
!endif

!define APP_NAME "Windows All-in-One Utility"
!define APP_EXE "windows-all-in-one-utility.exe"
!define WIDGETS "utility-widgets"
!define APP_ID "com.rafatahmed210907.windowsallinoneutility"
!define PUBLISHER "Tahsan Ahmed Rafat"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\WindowsAllInOneUtility"
; Shared with the app (core_system::autostart): same value name and flag.
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define RUN_VALUE "WindowsAllInOneUtility"
; Shared with core_system::elevated_start: the protected copy that starts as
; administrator at sign-in, and the file that says a user's task is on.
!define ELEVATED_DIR "$PROGRAMFILES64\WindowsAllInOneUtility"
!define ELEVATED_REMOVE "--remove-elevated-start"

Name "${APP_NAME}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\WindowsAllInOneUtility"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
RequestExecutionLevel user
ShowInstDetails nevershow
BrandingText "${APP_NAME} ${VERSION}"
!ifdef SIGN
  ; The uninstaller is made here, so only here it can be signed.
  !uninstfinalize '$%UTILITY_SIGN_COMMAND%' = 0
!endif

VIProductVersion "${VERSION_NUMBERS}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APP_NAME} Setup"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Copyright 2026 Tahsan Ahmed Rafat and contributors, Apache-2.0"

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "nsDialogs.nsh"

!define MUI_ICON "${ROOT}\crates\app\icons\icon.ico"
!define MUI_UNICON "${ROOT}\crates\app\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Welcome to ${APP_NAME} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Clean, debloat, monitor and tune Windows from one glassy app.$\r$\n$\r$\nIt installs just for you (no administrator rights needed) and every change it makes to Windows can be undone.$\r$\n$\r$\nClick Next to continue."

!define MUI_FINISHPAGE_TITLE "${APP_NAME} is ready"
!define MUI_FINISHPAGE_TEXT "Setup finished installing ${APP_NAME} ${VERSION}."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME} now"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Create a desktop shortcut"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateDesktopShortcut
!define MUI_PAGE_CUSTOMFUNCTION_SHOW FinishShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE FinishLeave

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${ROOT}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Var AutoStartBox
Var AutoStart
Var Relaunch

; -- Running instance --------------------------------------------------------

; Is this program of ours running? Windows doesn't let anybody open its file for
; writing then. Nothing is started to find out, and on a first install, when
; there is no such file, nothing happens at all.
!macro IS_RUNNING FILE RESULT
  StrCpy ${RESULT} 0
  ${If} ${FileExists} "${FILE}"
    ClearErrors
    FileOpen $9 "${FILE}" a
    ${If} ${Errors}
      StrCpy ${RESULT} 1
    ${Else}
      FileClose $9
    ${EndIf}
    ClearErrors
  ${EndIf}
!macroend

; Closes what has this file in use through the Restart Manager of Windows, as
; Windows Installer does: only programs that really use this very file.
!macro CLOSE_USER_OF FILE
  Push $R7
  Push $R8
  Push $R9
  System::Call 'rstrtmgr::RmStartSession(*i .R9, i 0, w .R8) i .R8'
  ${If} $R8 == 0
    System::Call '*(&w1024 "${FILE}") p .R8'
    System::Call '*(p R8) p .R7'
    System::Call 'rstrtmgr::RmRegisterResources(i R9, i 1, p R7, i 0, p 0, i 0, p 0)'
    ; 1: also if it doesn't answer, as it does not while it is in the tray.
    System::Call 'rstrtmgr::RmShutdown(i R9, i 1, p 0)'
    System::Call 'rstrtmgr::RmEndSession(i R9)'
    System::Free $R7
    System::Free $R8
  ${EndIf}
  Pop $R9
  Pop $R8
  Pop $R7
!macroend

; Utility Updater starts this setup and then exits. Wait for it, so its exe
; can be replaced (a running exe can't be overwritten).
!macro WAIT_FOR_UPDATER
  StrCpy $1 0
  ${Do}
    !insertmacro IS_RUNNING "$INSTDIR\utility-updater.exe" $0
    ${If} $0 == 0
      ${Break}
    ${EndIf}
    IntOp $1 $1 + 1
    ${If} $1 > 30
      ${Break}
    ${EndIf}
    Sleep 500
  ${Loop}
!macroend

!macro CLOSE_RUNNING_APP
  !insertmacro IS_RUNNING "$INSTDIR\${APP_EXE}" $0
  ${If} $0 == 1
    ${If} ${Silent}
      ; The app exits right after starting setup; give it a moment.
      StrCpy $1 0
      ${Do}
        Sleep 500
        !insertmacro IS_RUNNING "$INSTDIR\${APP_EXE}" $0
        IntOp $1 $1 + 1
        ${If} $1 > 9
          ${Break}
        ${EndIf}
      ${LoopUntil} $0 == 0
    ${Else}
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "${APP_NAME} is running. Setup will close it to continue." IDOK +2
      Abort
    ${EndIf}
    ${If} $0 == 1
    ${AndIf} ${FileExists} "$INSTDIR\utility-uninstaller.exe"
      ; Our own program closes it at once, and only the one in this folder.
      nsExec::Exec '"$INSTDIR\utility-uninstaller.exe" --close "$INSTDIR"'
      Pop $0
      Sleep 300
      !insertmacro IS_RUNNING "$INSTDIR\${APP_EXE}" $0
    ${EndIf}
    ${If} $0 == 1
      !insertmacro CLOSE_USER_OF "$INSTDIR\${APP_EXE}"
      Sleep 800
    ${EndIf}
  ${EndIf}
!macroend

; One of the programs: from this setup, or from beside it in a small update.
!macro PROGRAM NAME SOURCE
  !ifdef SMALL
    CopyFiles /SILENT "$EXEDIR\${NAME}" "$INSTDIR\${NAME}"
    Delete "$EXEDIR\${NAME}"
  !else
    File "/oname=${NAME}" "${SOURCE}"
  !endif
!macroend

Function .onInit
  !ifdef SMALL
    ; Alone it can't install anything.
    ${IfNot} ${FileExists} "$EXEDIR\${APP_EXE}"
    ${OrIfNot} ${FileExists} "$EXEDIR\utility-updater.exe"
    ${OrIfNot} ${FileExists} "$EXEDIR\${WIDGETS}.exe"
    ${OrIfNot} ${FileExists} "$EXEDIR\utility-uninstaller.exe"
      MessageBox MB_OK|MB_ICONEXCLAMATION "This is only a part of an update. Use the setup from the release page." /SD IDOK
      Abort
    ${EndIf}
  !endif
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/RELAUNCH" $R1
  ${IfNot} ${Errors}
    StrCpy $Relaunch "1"
  ${EndIf}
  !insertmacro CLOSE_RUNNING_APP
FunctionEnd

; -- Install -----------------------------------------------------------------

Section "Install"
  SetOutPath "$INSTDIR"
  !insertmacro PROGRAM "${APP_EXE}" "${SOURCE_EXE}"
  !insertmacro WAIT_FOR_UPDATER
  !insertmacro PROGRAM "utility-updater.exe" "${UPDATER_EXE}"
  ; The widgets may be on screen. A running program can't be overwritten, but
  ; it can be renamed; the app then restarts them in the new version.
  Delete "$INSTDIR\${WIDGETS}.old.exe"
  Rename "$INSTDIR\${WIDGETS}.exe" "$INSTDIR\${WIDGETS}.old.exe"
  ClearErrors
  !insertmacro PROGRAM "${WIDGETS}.exe" "${WIDGETS_EXE}"
  Delete "$INSTDIR\${WIDGETS}.old.exe"
  !insertmacro PROGRAM "utility-uninstaller.exe" "${UNINSTALLER_EXE}"
  File "/oname=WIDGETS-LICENSE.txt" "${ROOT}\vendor\smooth\LICENSE"
  File "/oname=WIDGETS-README.txt" "${ROOT}\vendor\smooth\README.txt"
  File "/oname=app.ico" "${ROOT}\crates\app\icons\icon.ico"
  File "/oname=LICENSE.txt" "${ROOT}\LICENSE"
  File "/oname=THIRD-PARTY-NOTICES.txt" "${ROOT}\THIRD_PARTY_NOTICES.md"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortcut "$SMPROGRAMS\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\Update ${APP_NAME}.lnk" "$INSTDIR\utility-updater.exe" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\Uninstall ${APP_NAME}.lnk" "$INSTDIR\utility-uninstaller.exe" "" "$INSTDIR\${APP_EXE}" 0

  ; Windows 11 has the WebView2 runtime, and nearly every Windows 10. Without it the app cannot start.
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    MessageBox MB_YESNO|MB_ICONINFORMATION "${APP_NAME} needs Microsoft's WebView2 runtime, which this PC does not have yet.$\r$\n$\r$\nOpen Microsoft's download page now? Install it, then start the app." /SD IDNO IDNO no_runtime
      ExecShell "open" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
    no_runtime:
  ${EndIf}

  ; Toast notifications show the app's name and icon for this ID.
  WriteRegStr HKCU "Software\Classes\AppUserModelId\${APP_ID}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\AppUserModelId\${APP_ID}" "IconUri" "$INSTDIR\app.ico"

  ; Settings > Apps entry.
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\utility-uninstaller.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "https://github.com/rafatahmed210907/desktopsoftware-claude"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "HelpLink" "https://github.com/rafatahmed210907/desktopsoftware-claude/issues"
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" "$0"

  ${If} ${Silent}
    ; Updates keep the user's shortcut and autostart choices as they were.
    ${If} $Relaunch == "1"
      Exec '"$INSTDIR\${APP_EXE}"'
    ${EndIf}
  ${EndIf}
SectionEnd

Function CreateDesktopShortcut
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
FunctionEnd

; Adds a "Start with Windows" checkbox under the desktop-shortcut one,
; measuring that checkbox so it lines up on every DPI.
Function FinishShow
  System::Call "*(i,i,i,i) p.r1"
  System::Call "user32::GetWindowRect(p $mui.FinishPage.ShowReadme, p r1)"
  System::Call "user32::MapWindowPoints(p 0, p $mui.FinishPage, p r1, i 2)"
  System::Call "*$1(i.r2, i.r3, i.r4, i.r5)"
  System::Free $1
  IntOp $6 $5 - $3
  IntOp $7 $5 + 6
  IntOp $8 $4 - $2
  ${NSD_CreateCheckbox} $2 $7 $8 $6 "Start with Windows (opens minimized when you sign in)"
  Pop $AutoStartBox
  SetCtlColors $AutoStartBox "" "ffffff"
  ReadRegStr $0 HKCU "${RUN_KEY}" "${RUN_VALUE}"
  ${If} $0 != ""
    ${NSD_Check} $AutoStartBox
  ${EndIf}
  ; Already starting as administrator: only the app can change that.
  Call ElevatedStartIsOn
  Pop $0
  ${If} $0 == "1"
    ${NSD_Check} $AutoStartBox
    EnableWindow $AutoStartBox 0
  ${EndIf}
FunctionEnd

; Pushes "1" when this user's elevated sign-in task is on.
Function ElevatedStartIsOn
  ReadEnvStr $0 USERNAME
  ${If} ${FileExists} "${ELEVATED_DIR}\$0.task.xml"
    Push "1"
  ${Else}
    Push "0"
  ${EndIf}
FunctionEnd

Function FinishLeave
  Call ElevatedStartIsOn
  Pop $0
  ${If} $0 == "1"
    Return
  ${EndIf}
  ${NSD_GetState} $AutoStartBox $AutoStart
  ${If} $AutoStart == ${BST_CHECKED}
    WriteRegStr HKCU "${RUN_KEY}" "${RUN_VALUE}" '"$INSTDIR\${APP_EXE}" --autostart'
  ${Else}
    DeleteRegValue HKCU "${RUN_KEY}" "${RUN_VALUE}"
  ${EndIf}
FunctionEnd

; -- Uninstall ---------------------------------------------------------------

; To the Recycle Bin, never away for good. $1 is the folder.
!macro RECYCLE FOLDER
  StrCpy $1 "${FOLDER}"
  ${If} ${FileExists} "$1\*.*"
    ; The path ends with two zeros: the buffer is filled with them.
    System::Call '*(&w1024 "$1")p.r2'
    ; FO_DELETE; undo, no question, no window, but a warning before anything is lost.
    System::Call '*(p 0, i 3, p r2, p 0, &i2 0x4454, i 0, p 0, p 0)p.r3'
    System::Call 'shell32::SHFileOperationW(p r3)i.r4'
    System::Free $3
    System::Free $2
  ${EndIf}
!macroend

; utility-uninstaller.exe has closed this copy already and passes /CLOSED:
; closing by name would also end a portable copy elsewhere.
Function un.onInit
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/CLOSED" $R1
  ${If} ${Errors}
    !insertmacro CLOSE_RUNNING_APP
  ${EndIf}
FunctionEnd

Section "Uninstall"
  ; The administrator sign-in task and its copy in Program Files need
  ; elevation to remove (one UAC prompt, only when they exist).
  ReadEnvStr $0 USERNAME
  ${If} ${FileExists} "${ELEVATED_DIR}\$0.task.xml"
  ${OrIf} ${FileExists} "${ELEVATED_DIR}\$0.home.txt"
    ClearErrors
    ExecShellWait "runas" "$INSTDIR\${APP_EXE}" "${ELEVATED_REMOVE}" SW_HIDE
    ${If} ${FileExists} "${ELEVATED_DIR}\$0.task.xml"
      MessageBox MB_OK|MB_ICONEXCLAMATION "The administrator sign-in start wasn't removed, so uninstalling stopped. Run it again and choose Yes when Windows asks for permission." /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}

  ; The monitors get their own colours back; the graphics driver would keep some.
  ${If} ${FileExists} "$INSTDIR\${APP_EXE}"
    nsExec::Exec '"$INSTDIR\${APP_EXE}" --before-uninstall'
    Pop $0
  ${EndIf}

  ; Ends the widgets (the Windows taskbar comes back) and takes back what they
  ; set up outside their own folder. Their guard process ends a moment later.
  ${If} ${FileExists} "$INSTDIR\${WIDGETS}.exe"
    nsExec::Exec '"$INSTDIR\${WIDGETS}.exe" --quit'
    Pop $0
    nsExec::Exec '"$INSTDIR\${WIDGETS}.exe" --restore'
    Pop $0
    nsExec::Exec '"$INSTDIR\${WIDGETS}.exe" --forget'
    Pop $0
    StrCpy $1 0
    ${Do}
      ClearErrors
      Delete "$INSTDIR\${WIDGETS}.exe"
      ${IfNot} ${Errors}
        ${Break}
      ${EndIf}
      IntOp $1 $1 + 1
      Sleep 500
    ${LoopUntil} $1 > 20
  ${EndIf}
  Delete "$INSTDIR\${WIDGETS}.old.exe"
  Delete "$INSTDIR\WIDGETS-LICENSE.txt"
  Delete "$INSTDIR\WIDGETS-README.txt"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\windows-all-in-one-utility.update.exe"
  Delete "$INSTDIR\windows-all-in-one-utility.old.exe"
  Delete "$INSTDIR\utility-updater.exe"
  Delete "$INSTDIR\utility-updater.old.exe"
  Delete "$INSTDIR\utility-uninstaller.exe"
  Delete "$INSTDIR\app.ico"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\Update ${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\Uninstall ${APP_NAME}.lnk"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  ; A portable copy may have written it for itself.
  ReadRegStr $0 HKCU "${RUN_KEY}" "${RUN_VALUE}"
  ${If} $0 == '"$INSTDIR\${APP_EXE}" --autostart'
    DeleteRegValue HKCU "${RUN_KEY}" "${RUN_VALUE}"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\${APP_ID}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  ; User data (settings, quarantine, audit log, logs) stays unless asked:
  ; quarantined files may still be needed.
  ${IfNot} ${Silent}
    MessageBox MB_YESNO|MB_ICONQUESTION "Keep your settings for the next time you install the app?$\r$\n$\r$\nYes: your settings, the layout of the widgets, notes, clipboard list and quarantined files stay as they are.$\r$\n$\r$\nNo: they are moved to the Recycle Bin." IDYES keep_data
      !insertmacro RECYCLE "$APPDATA\${APP_ID}"
      ; Only what the browser part keeps for itself.
      !insertmacro RECYCLE "$LOCALAPPDATA\${APP_ID}"
      ; The original Smooth keeps its data in the same folder.
      ${IfNot} ${FileExists} "$LOCALAPPDATA\Programs\Smooth\smooth.exe"
        !insertmacro RECYCLE "$LOCALAPPDATA\Smooth"
      ${EndIf}
      !insertmacro RECYCLE "$LOCALAPPDATA\rafatahmed210907\WindowsAllInOneUtility"
    keep_data:
  ${EndIf}
SectionEnd
