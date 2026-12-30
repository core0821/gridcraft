; Installer for this modified GridCraft, for the current Windows account only (no administrator
; rights). It has its own name, folder and registry entries, so the original GridCraft can stay
; installed beside it. Build it with build.sh, which passes VERSION, SOURCE, ICON and OUTFILE.
Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
ManifestDPIAware true

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

!define APP "GridCraft Pretendard"
!define ID "GridCraftPretendard"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${ID}"

Name "${APP}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP}"
InstallDirRegKey HKCU "Software\${ID}" "InstallDir"
BrandingText "${APP} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GridCraft authors. MIT OR Apache-2.0. Modified version."

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\gridcraft.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Korean"

; A running gridcraft.exe cannot be replaced or deleted: ask for it to be closed first. A silent
; run stops instead.
!macro WaitUntilClosed UN
Function ${UN}WaitUntilClosed
  ${If} ${FileExists} "$INSTDIR\gridcraft.exe"
    ${Do}
      ClearErrors
      FileOpen $0 "$INSTDIR\gridcraft.exe" a
      ${IfNot} ${Errors}
        FileClose $0
        ${ExitDo}
      ${EndIf}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${APP}이(가) 실행 중입니다. 작업을 저장하고 프로그램을 닫은 뒤 [다시 시도]를 누르세요." /SD IDCANCEL IDRETRY +2
      Abort
    ${Loop}
  ${EndIf}
FunctionEnd
!macroend
!insertmacro WaitUntilClosed ""
!insertmacro WaitUntilClosed "un."

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "64비트 Windows에서만 설치할 수 있습니다." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

!macro OpenWith EXT PROGID
  WriteRegStr HKCU "Software\Classes\${EXT}\OpenWithProgids" "${PROGID}" ""
!macroend
!macro ProgId PROGID LABEL
  WriteRegStr HKCU "Software\Classes\${PROGID}" "" "${LABEL}"
  WriteRegStr HKCU "Software\Classes\${PROGID}\DefaultIcon" "" '"$INSTDIR\gridcraft.exe",0'
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open" "FriendlyAppName" "${APP}"
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open\command" "" '"$INSTDIR\gridcraft.exe" "%1"'
!macroend

Section "프로그램 (필수)" SecApp
  SectionIn RO
  Call WaitUntilClosed
  SetOutPath "$INSTDIR\licenses"
  File "${SOURCE}/licenses/*"
  SetOutPath "$INSTDIR"
  File "${SOURCE}/gridcraft.exe"
  File "${SOURCE}/ATTRIBUTION.md"
  File "${SOURCE}/LICENSE-APACHE"
  File "${SOURCE}/LICENSE-MIT"
  File "${SOURCE}/NOTICE"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\gridcraft.exe"

  WriteRegStr HKCU "Software\${ID}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\gridcraft.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

Section "바탕 화면 바로 가기" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\gridcraft.exe"
SectionEnd

; Adds the app to Explorer's "Open with" list. The default app of these files is left alone.
Section "파일의 '연결 프로그램' 목록에 추가" SecOpenWith
  !insertmacro ProgId "${ID}.Workbook" "GridCraft Workbook"
  !insertmacro ProgId "${ID}.TextData" "GridCraft Text Data"
  !insertmacro OpenWith ".xlsx" "${ID}.Workbook"
  !insertmacro OpenWith ".xlsm" "${ID}.Workbook"
  !insertmacro OpenWith ".xlsb" "${ID}.Workbook"
  !insertmacro OpenWith ".ods" "${ID}.Workbook"
  !insertmacro OpenWith ".csv" "${ID}.TextData"
  !insertmacro OpenWith ".tsv" "${ID}.TextData"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

; Removes only what the installer wrote. Settings and workbooks stay.
Section "Uninstall"
  Call un.WaitUntilClosed
  !macro ForgetOpenWith EXT PROGID
    DeleteRegValue HKCU "Software\Classes\${EXT}\OpenWithProgids" "${PROGID}"
  !macroend
  !insertmacro ForgetOpenWith ".xlsx" "${ID}.Workbook"
  !insertmacro ForgetOpenWith ".xlsm" "${ID}.Workbook"
  !insertmacro ForgetOpenWith ".xlsb" "${ID}.Workbook"
  !insertmacro ForgetOpenWith ".ods" "${ID}.Workbook"
  !insertmacro ForgetOpenWith ".csv" "${ID}.TextData"
  !insertmacro ForgetOpenWith ".tsv" "${ID}.TextData"
  DeleteRegKey HKCU "Software\Classes\${ID}.Workbook"
  DeleteRegKey HKCU "Software\Classes\${ID}.TextData"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  Delete "$DESKTOP\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}.lnk"
  !include "${LICENCE_LIST}"
  RMDir "$INSTDIR\licenses"
  Delete "$INSTDIR\gridcraft.exe"
  Delete "$INSTDIR\ATTRIBUTION.md"
  Delete "$INSTDIR\LICENSE-APACHE"
  Delete "$INSTDIR\LICENSE-MIT"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "Software\${ID}"
SectionEnd
