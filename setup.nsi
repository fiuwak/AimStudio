Target amd64-unicode
Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "LogicLib.nsh"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AimStudioKovaaks"
!define BIN "$LOCALAPPDATA\Programs\Aim Studio"
!define META "$LOCALAPPDATA\AimStudio\Setup"
Name "Aim Studio 1.10"
Caption "Установка Aim Studio 1.10"
OutFile "../v110/AimStudio-Setup-1.10-x64.exe"
InstallDir "${BIN}"
BrandingText "Aim Studio   /   1.10"
VIProductVersion "1.10.0.0"
VIAddVersionKey "ProductName" "Aim Studio"
VIAddVersionKey "ProductVersion" "1.10.0"
VIAddVersionKey "FileDescription" "Aim Studio Setup"
VIAddVersionKey "FileVersion" "1.10.0"
VIAddVersionKey "LegalCopyright" "Aim Studio"
!define MUI_ICON "studio.ico"
!define MUI_UNICON "studio.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "setup-art.bmp"
!define MUI_WELCOMEPAGE_TITLE "Установка Aim Studio 1.10"
!define MUI_WELCOMEPAGE_TEXT "Настройки, темы, прицелы и звуки для KovaaK’s.$\r$\n$\r$\nУстановщик добавит приложение и создаст ярлык на рабочем столе. Права администратора не нужны.$\r$\n$\r$\nЕсли Aim Studio открыта, закрой её перед установкой. Настройки игры и скачанные темы сохранятся."
!define MUI_WELCOMEPAGE_BUTTON "Установить"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "Aim Studio установлена"
!define MUI_FINISHPAGE_TEXT "Ярлык уже на рабочем столе.$\r$\n$\r$\nОткрой раздел «Звуки» в каталоге и выбери готовый набор. Перед применением закрой игру."
!define MUI_FINISHPAGE_RUN "${BIN}\AimStudio.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Запустить Aim Studio"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"
Section "Aim Studio"
SetShellVarContext current
SetRegView 64
SetOutPath "${BIN}"
SetOverwrite on
File "../v110/AimStudio.exe"
CreateShortCut "$DESKTOP\Aim Studio.lnk" "${BIN}\AimStudio.exe" "" "${BIN}\AimStudio.exe" 0
CreateShortCut "$SMPROGRAMS\Aim Studio.lnk" "${BIN}\AimStudio.exe" "" "${BIN}\AimStudio.exe" 0
CreateDirectory "${META}"
WriteUninstaller "${META}\Uninstall.exe"
SetOutPath "${META}"
File "audio-notices.txt"
File /oname=NotoSans-License.txt "fonts/LICENSE.txt"
WriteRegStr HKCU "${APPKEY}" "DisplayName" "Aim Studio"
WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "1.10.0"
WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "${BIN}\AimStudio.exe"
WriteRegStr HKCU "${APPKEY}" "InstallLocation" "${BIN}"
WriteRegStr HKCU "${APPKEY}" "UninstallString" '"${META}\Uninstall.exe"'
WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SetOutPath "${BIN}"
SectionEnd
Function un.onInit
StrCpy $INSTDIR "${BIN}"
FunctionEnd
Section "Uninstall"
SetRegView 64
SetShellVarContext current
ClearErrors
Delete "${BIN}\AimStudio.exe"
IfErrors 0 +3
MessageBox MB_ICONSTOP "Закрой Aim Studio и повтори удаление." /SD IDOK
Abort
Delete "$DESKTOP\Aim Studio.lnk"
Delete "$SMPROGRAMS\Aim Studio.lnk"
DeleteRegKey HKCU "${APPKEY}"
Delete "${META}\audio-notices.txt"
Delete "${META}\NotoSans-License.txt"
Delete "${META}\Uninstall.exe"
RMDir "${META}"
RMDir "${BIN}"
SectionEnd
