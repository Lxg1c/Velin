Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"

Name "Velin"
OutFile "..\target\release\Velin-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Velin"
SetCompressor /SOLID lzma
ShowInstDetails nevershow
ShowUninstDetails nevershow
VIProductVersion "0.1.10.0"
VIAddVersionKey "ProductName" "Velin"
VIAddVersionKey "FileDescription" "Velin · Установка"
VIAddVersionKey "LegalCopyright" "Velin contributors"
VIAddVersionKey "FileVersion" "0.1.10"
!define MUI_ICON "..\assets\velin.ico"
!define MUI_UNICON "..\assets\velin.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\Velin.exe"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!define MUI_WELCOMEPAGE_TEXT "Velin хранит пароли на вашем устройстве. Для установки закройте запущенную копию через значок в области уведомлений.$\r$\n$\r$\nПонадобится Microsoft Edge WebView2 Runtime. Хранилище создаётся при первом запуске."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Velin"
Section
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "/oname=Velin.exe" "..\target\release\velin.exe"
  !ifdef GNU_LOADER
    File "..\target\release\WebView2Loader.dll"
  !endif
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Velin.lnk" "$INSTDIR\Velin.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Velin"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "0.1.10"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\Velin.exe"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

; Keep the independently stored vault on uninstall.
Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Velin.lnk"
  Delete "$INSTDIR\Velin.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
