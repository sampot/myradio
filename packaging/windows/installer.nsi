; MyRadio Windows 安裝程式(T3.6)— NSIS 3 腳本
; 用法(於 windows-latest 或本機 Windows,先跑 cargo build --release):
;   makensis packaging/windows/installer.nsi
; 產出:dist/MyRadio-<version>-setup.exe

!define APP_NAME "MyRadio"
!define APP_EXE "myradio.exe"
!define COMPANY "sampot"
!define WEBSITE "https://github.com/sampot/myradio"

; 版本由 CI 以 /D 注入:cargo 版本同步(见 release.yml)
!ifdef APP_VERSION
  !define VERSION "${APP_VERSION}"
!else
  !define VERSION "0.0.0"
!endif

Unicode true
!include "MUI2.nsh"

Name "${APP_NAME} ${VERSION}"
OutFile "..\..\dist\${APP_NAME}-${VERSION}-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "Software\${COMPANY}\${APP_NAME}" ""
RequestExecutionLevel user ; 免管理員(per-user 安裝)

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "TradChinese"

Section "Install"
  SetOutPath "$INSTDIR"
  File "..\..\target\release\${APP_EXE}"
  File "..\..\assets\icons\myradio.ico"

  ; 開始功能表 + 桌面捷徑
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "$INSTDIR\myradio.ico"
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "$INSTDIR\myradio.ico"

  ; 未安裝程式清單(可從控制台解除安裝)
  WriteRegStr HKCU "Software\${COMPANY}\${APP_NAME}" "" $INSTDIR
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "Publisher" "${COMPANY}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "UninstallString" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "InstallLocation" "$INSTDIR"
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "Software\${COMPANY}\${APP_NAME}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
SectionEnd