Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "FileFunc.nsh"

Name "Velin"
OutFile "..\target\release\Velin-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Velin"
SetCompressor /SOLID lzma
ShowInstDetails nevershow
ShowUninstDetails nevershow
VIProductVersion "0.1.11.0"
VIAddVersionKey "ProductName" "Velin"
VIAddVersionKey "FileDescription" "Velin · Установка"
VIAddVersionKey "LegalCopyright" "Velin contributors"
VIAddVersionKey "FileVersion" "0.1.11"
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
Var Update
Var StageExe
!ifdef GNU_LOADER
  Var StageLoader
!endif

; Only the in-app /S /VELINUPDATE=<pid> flow waits and restarts. A normal
; silent installation still never starts the app. Do not terminate processes.
Function .onInit
  StrCpy $Update 0
  IfSilent 0 done
  ${GetParameters} $0
  ${GetOptions} $0 "/VELINUPDATE=" $1
  IfErrors done
  StrCmp $1 "" failed
  StrCmp $INSTDIR "$LOCALAPPDATA\Programs\Velin" 0 failed
  IfFileExists "$INSTDIR\Velin.exe" 0 failed
  ; SYNCHRONIZE only. ERROR_INVALID_PARAMETER means the app already exited.
  System::Call 'kernel32::OpenProcess(i 0x00100000, i 0, i r1) p.r2 ?e'
  Pop $3
  ${If} $2 == 0
    StrCmp $3 87 ready failed
  ${EndIf}
  System::Call 'kernel32::WaitForSingleObject(p r2, i 30000) i.r3'
  System::Call 'kernel32::CloseHandle(p r2)'
  StrCmp $3 0 ready
  failed:
    MessageBox MB_OK|MB_ICONEXCLAMATION "Не удалось дождаться выхода из Velin. Закройте приложение и повторите обновление."
    Abort
  ready:
    StrCpy $Update 1
  done:
FunctionEnd

Section
  SetShellVarContext current
  ClearErrors
  SetOutPath "$INSTDIR"
  IfErrors failed
  ${If} $Update == 1
    ; Stage on the destination volume. Keep the existing executable intact
    ; until extraction and replacement of the optional loader have succeeded.
    GetTempFileName $StageExe "$INSTDIR"
    IfErrors failed
    !ifdef GNU_LOADER
      GetTempFileName $StageLoader "$INSTDIR"
      IfErrors failed
    !endif
  ${Else}
    StrCpy $StageExe "$INSTDIR\Velin.exe"
    !ifdef GNU_LOADER
      StrCpy $StageLoader "$INSTDIR\WebView2Loader.dll"
    !endif
  ${EndIf}
  File "/oname=$StageExe" "..\target\release\velin.exe"
  IfErrors failed
  !ifdef GNU_LOADER
    File "/oname=$StageLoader" "..\target\release\WebView2Loader.dll"
    IfErrors failed
  !endif
  ${If} $Update == 1
    ; MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH.
    !ifdef GNU_LOADER
      System::Call 'kernel32::MoveFileExW(w "$StageLoader", w "$INSTDIR\WebView2Loader.dll", i 9) i.r0'
      StrCmp $0 0 failed
    !endif
    System::Call 'kernel32::MoveFileExW(w "$StageExe", w "$INSTDIR\Velin.exe", i 9) i.r0'
    StrCmp $0 0 failed
  ${EndIf}
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Velin.lnk" "$INSTDIR\Velin.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Velin"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "0.1.11"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\Velin.exe"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ${If} $Update == 1
    ClearErrors
    Exec '"$INSTDIR\Velin.exe"'
    IfErrors 0 done
    MessageBox MB_OK|MB_ICONEXCLAMATION "Обновление установлено. Откройте Velin из меню «Пуск»."
  ${EndIf}
  Goto done
  failed:
    ${If} $Update == 1
      Delete "$StageExe"
      !ifdef GNU_LOADER
        Delete "$StageLoader"
      !endif
      MessageBox MB_OK|MB_ICONEXCLAMATION "Не удалось установить обновление. Закройте Velin и повторите установку."
    ${EndIf}
    Abort
  done:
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
