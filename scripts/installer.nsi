; Windows All-in-One Utility - per-user setup wizard.
;
; Built by scripts/package-release.ps1:
;   makensis /DVERSION=1.2.3 /DSOURCE_EXE=...\app.exe /DUPDATER_EXE=...\utility-updater.exe /DROOT=<repo> /DOUT_FILE=...\setup.exe installer.nsi
;
; - Installs per user (no admin) to %LOCALAPPDATA%\Programs\WindowsAllInOneUtility.
; - Finish page: Launch now, Create a desktop shortcut, Start with Windows.
; - Registers in Settings > Apps with version, size and uninstaller.
; - Silent mode for the in-app updater: setup.exe /S /RELAUNCH upgrades in
;   place, keeps the user's choices and restarts the app.

Unicode true
SetCompressor /SOLID lzma

!ifndef VERSION
  !error "Pass /DVERSION=x.y.z"
!endif
!ifndef SOURCE_EXE
  !error "Pass /DSOURCE_EXE=path\to\windows-all-in-one-utility.exe"
!endif
!ifndef UPDATER_EXE
  !error "Pass /DUPDATER_EXE=path\to\utility-updater.exe"
!endif
!ifndef ROOT
  !error "Pass /DROOT=path\to\repository"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "windows-all-in-one-utility-${VERSION}-setup.exe"
!endif

!define APP_NAME "Windows All-in-One Utility"
!define APP_EXE "windows-all-in-one-utility.exe"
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

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APP_NAME} Setup"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Apache-2.0"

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

; Utility Updater starts this setup and then exits. Wait for it, so its exe
; can be replaced (a running exe can't be overwritten).
!macro WAIT_FOR_UPDATER
  StrCpy $1 0
  ${Do}
    nsExec::Exec 'cmd /c tasklist /FI "IMAGENAME eq utility-updater.exe" /NH | find /I "utility-updater.exe"'
    Pop $0
    ${If} $0 != 0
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
  ; find's exit code is 0 when the exe is listed (independent of the
  ; Windows display language, unlike tasklist's own messages).
  nsExec::Exec 'cmd /c tasklist /FI "IMAGENAME eq ${APP_EXE}" /NH | find /I "${APP_EXE}"'
  Pop $0
  ${If} $0 == 0
    ${If} ${Silent}
      ; The updater exits right after starting setup; give it a moment.
      Sleep 2500
    ${Else}
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "${APP_NAME} is running. Setup will close it to continue." IDOK +2
      Abort
    ${EndIf}
    nsExec::Exec 'taskkill /IM "${APP_EXE}" /F'
    Pop $0
    Sleep 800
  ${EndIf}
!macroend

Function .onInit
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
  File "/oname=${APP_EXE}" "${SOURCE_EXE}"
  !insertmacro WAIT_FOR_UPDATER
  File "/oname=utility-updater.exe" "${UPDATER_EXE}"
  File "/oname=app.ico" "${ROOT}\crates\app\icons\icon.ico"
  File "/oname=LICENSE.txt" "${ROOT}\LICENSE"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortcut "$SMPROGRAMS\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\Update ${APP_NAME}.lnk" "$INSTDIR\utility-updater.exe" "" "$INSTDIR\${APP_EXE}" 0

  ; Toast notifications show the app's name and icon for this ID.
  WriteRegStr HKCU "Software\Classes\AppUserModelId\${APP_ID}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\AppUserModelId\${APP_ID}" "IconUri" "$INSTDIR\app.ico"

  ; Settings > Apps entry.
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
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

Function un.onInit
  !insertmacro CLOSE_RUNNING_APP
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

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\windows-all-in-one-utility.update.exe"
  Delete "$INSTDIR\windows-all-in-one-utility.old.exe"
  Delete "$INSTDIR\utility-updater.exe"
  Delete "$INSTDIR\utility-updater.old.exe"
  Delete "$INSTDIR\app.ico"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\Update ${APP_NAME}.lnk"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  DeleteRegValue HKCU "${RUN_KEY}" "${RUN_VALUE}"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\${APP_ID}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  ; User data (settings, quarantine, audit log, logs) stays unless asked:
  ; quarantined files may still be needed.
  ${IfNot} ${Silent}
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Also delete your settings, audit log, logs and quarantined files?$\r$\n$\r$\nChoose No to keep them for a future install." IDNO keep_data
      RMDir /r "$APPDATA\${APP_ID}"
      RMDir /r "$LOCALAPPDATA\${APP_ID}"
      RMDir /r "$LOCALAPPDATA\rafatahmed210907\WindowsAllInOneUtility"
    keep_data:
  ${EndIf}
SectionEnd
