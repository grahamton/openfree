; Builds dist\OpenFree-setup.exe. See README.md.
Unicode true
!define VERSION "2.0.0"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenFree"
!include MUI2.nsh
Name "OpenFree"
OutFile "..\dist\OpenFree-setup.exe"
; Just for this user, so Windows never asks for an administrator.
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\OpenFree"
SetCompressor /SOLID lzma
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\openfree.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section
  nsExec::Exec 'taskkill /F /IM openfree.exe'
  Pop $0
  Sleep 500
  SetOutPath "$INSTDIR"
  File "..\target\release\openfree.exe"
  SetOutPath "$INSTDIR\engine"
  File "..\engine\llama-server.exe"
  File "..\engine\llama-server-impl.dll"
  File "..\engine\llama.dll"
  File "..\engine\llama-common.dll"
  File "..\engine\mtmd.dll"
  File "..\engine\ggml*.dll"
  File "..\engine\libomp.dll"
  File "..\engine\LICENSE*"
  File "licenses\llama.cpp.txt"
  SetOutPath "$INSTDIR"
  CreateShortcut "$SMPROGRAMS\OpenFree.lnk" "$INSTDIR\openfree.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "OpenFree"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\openfree.exe"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
SectionEnd

Section Uninstall
  nsExec::Exec 'taskkill /F /IM openfree.exe'
  Pop $0
  Sleep 500
  Delete "$INSTDIR\openfree.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\engine"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\OpenFree.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OpenFree"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
