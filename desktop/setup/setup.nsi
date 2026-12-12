Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include MUI2.nsh
!include x64.nsh
!include WinVer.nsh
Name "Freehand Desktop"
OutFile "Freehand-Desktop-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Freehand Desktop"
!define APP "freehand-desktop.exe"
!define RUNTIME "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define WSL "$WINDIR\Sysnative\wsl.exe"
!define PS "$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe"
!ifdef SMOKE
!define KEY "Software\FreehandDesktopSetupTest-${SMOKE}"
!define ENV "/usr/bin/env HOME=/tmp/${SMOKE}"
!define LINK "Freehand-Test-${SMOKE}"
!else
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\FreehandDesktop"
!define ENV ""
!define LINK "Freehand Desktop"
!endif
!define MUI_ICON "freehand.ico"
!define MUI_UNICON "freehand.ico"
!define MUI_WELCOMEPAGE_TITLE "Install Freehand Desktop"
!define MUI_WELCOMEPAGE_TEXT "This community app uses Ubuntu on WSL 2. Setup checks Windows, then downloads FreeHand, Jujutsu and their dependencies over HTTPS.$\r$\n$\r$\nIf prompted, approve Windows features or create your Ubuntu username and password. You may need to restart and reopen Setup.$\r$\n$\r$\nClose older Desktop windows and finish active work first. Your projects and chat history are kept. Sign in to your own AI provider after setup."
!define MUI_WELCOMEPAGE_BUTTON "Install"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP}"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
ShowInstDetails show
Function .onInit
!ifdef SMOKE
  StrCpy $INSTDIR "$TEMP\${SMOKE}"
!endif
  ${IfNot} ${IsNativeAMD64}
  ${OrIfNot} ${AtLeastBuild} 22000
    MessageBox MB_ICONSTOP "Requires Windows 11 x64." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

!macro fail reason
  DetailPrint "${reason}"
  MessageBox MB_ICONSTOP "${reason}" /SD IDOK
  SetErrorLevel 1
  Abort
!macroend

Function WebView
  DetailPrint "1/4  Checking WebView2..."
  ReadRegStr $0 HKLM "${RUNTIME}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "${RUNTIME}" "pv"
    ${If} $0 == ""
    ${OrIf} $0 == "0.0.0.0"
      MessageBox MB_OKCANCEL "Install Microsoft Edge WebView2 Runtime from Microsoft?" /SD IDCANCEL IDOK +2
        Abort
      nsExec::ExecToLog `"${PS}" -NoProfile -NonInteractive -Command "$$ErrorActionPreference='Stop'; $$f=Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()+'.exe'); try { Invoke-WebRequest -UseBasicParsing -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $$f; $$sig=Get-AuthenticodeSignature -LiteralPath $$f; if ($$sig.Status -ne 'Valid' -or $$sig.SignerCertificate.Subject -notmatch '(^|, )O=Microsoft Corporation(,|$$)') {throw 'Invalid Microsoft signature'}; exit (Start-Process -Wait -PassThru -FilePath $$f -ArgumentList '/silent /install').ExitCode } finally { Remove-Item -LiteralPath $$f -ErrorAction SilentlyContinue }"`
      Pop $0
      ${If} $0 != 0
        !insertmacro fail "WebView2 installation failed. Check your connection and retry."
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd

Function Ubuntu
  DetailPrint "2/4  Checking Ubuntu on WSL 2..."
  nsExec::Exec /TIMEOUT=30000 '"${WSL}" --status'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_OKCANCEL "Enable Windows Subsystem for Linux? Windows may ask for administrator permission and a restart." /SD IDCANCEL IDOK +2
      Abort
    nsExec::ExecToLog `"${PS}" -NoProfile -NonInteractive -Command "$$ErrorActionPreference='Stop'; exit (Start-Process -Verb RunAs -FilePath (Join-Path $$env:SystemRoot 'System32\wsl.exe') -ArgumentList '--install --no-distribution' -PassThru -Wait).ExitCode"`
    Pop $0
    ${If} $0 != 0
    ${AndIf} $0 != 3010
      !insertmacro fail "WSL setup could not finish. Check virtualization and Windows Update, then retry."
    ${EndIf}
    MessageBox MB_OK "Restart Windows, then reopen this installer to continue." /SD IDOK
    SetErrorLevel 3010
    Quit
  ${EndIf}
  nsExec::Exec `"${PS}" -NoProfile -NonInteractive -Command "if ((Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss -ErrorAction Ignore | Get-ItemProperty).DistributionName -contains 'Ubuntu') {exit 0}; exit 1"`
  Pop $0
  ${If} $0 != 0
    MessageBox MB_OKCANCEL "Install Ubuntu on WSL 2? This download may take a few minutes. In the Ubuntu window, create your Linux username and password if asked." /SD IDCANCEL IDOK +2
      Abort
    ExecWait '"${WSL}" --install -d Ubuntu --no-launch' $0
    ${If} $0 != 0
      !insertmacro fail "Could not install Ubuntu. Restart Windows and run Setup again."
    ${EndIf}
    ExecWait '"${WSL}" -d Ubuntu --cd ~ --exec /usr/bin/id -u' $0
  ${EndIf}
  nsExec::ExecToLog '"${WSL}" -d Ubuntu --cd "$PLUGINSDIR" --exec ${ENV} /bin/bash ./backend.sh --check'
  Pop $0
  ${If} $0 == 44
    MessageBox MB_OKCANCEL "Install missing Ubuntu utilities via apt (Git, Python 3, certificates, curl and system tools)?" /SD IDCANCEL IDOK +2
      Abort
    nsExec::ExecToLog '"${WSL}" -d Ubuntu -u root --cd / --exec /usr/bin/apt-get update'
    Pop $0
    ${If} $0 == 0
      nsExec::ExecToLog '"${WSL}" -d Ubuntu -u root --cd / --exec /usr/bin/env DEBIAN_FRONTEND=noninteractive /usr/bin/apt-get -y --no-remove --no-install-recommends install git python3 ca-certificates curl iproute2 procps util-linux'
      Pop $0
    ${EndIf}
  ${EndIf}
  ${If} $0 != 0
    !insertmacro fail "Open Ubuntu once to complete account setup. Check WSL 2 and your internet connection, then retry."
  ${EndIf}
FunctionEnd

Section Install
  InitPluginsDir
!ifndef SMOKE
  nsExec::Exec `"${PS}" -NoProfile -NonInteractive -Command "if (Get-Process -Name freehand-desktop -ErrorAction Ignore) {exit 1}; exit 0"`
  Pop $0
  ${If} $0 == 1
    !insertmacro fail "Close Freehand Desktop before installing this update."
  ${EndIf}
!endif
  SetOutPath "$PLUGINSDIR"
  File backend.sh requirements.txt freehand-tree SKILL.md
  File /r integration examples
  Call WebView
  Call Ubuntu
  DetailPrint "3/4  Installing the private FreeHand runtime, Swarm, Media and Jujutsu..."
  nsExec::ExecToLog '"${WSL}" -d Ubuntu --cd "$PLUGINSDIR" --exec ${ENV} /bin/bash ./backend.sh'
  Pop $0
  ${If} $0 != 0
    !insertmacro fail "Backend setup failed ($0). Review the details above. Check network and disk space, then retry."
  ${EndIf}
  DetailPrint "4/4  Installing Windows app and shortcuts..."
  SetOutPath "$INSTDIR"
  File ${APP} LICENSE LICENSE.FreeHand
  File /oname=freehand.png desktop\assets\favicon.png
  ClearErrors
  CreateShortCut "$DESKTOP\${LINK}.lnk" "$INSTDIR\${APP}"
  CreateShortCut "$SMPROGRAMS\${LINK}.lnk" "$INSTDIR\${APP}"
!ifndef SMOKE
  SetRegView 64
  WriteRegStr HKCU "Software\Classes\AppUserModelId\Freehand.Desktop" "DisplayName" "Freehand Desktop"
  WriteRegStr HKCU "Software\Classes\AppUserModelId\Freehand.Desktop" "IconUri" "$INSTDIR\freehand.png"
  SetRegView 32
!endif
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Freehand Desktop"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "0.7.1-rc.2"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\${APP}"
  WriteRegStr HKCU "${KEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  ${If} ${Errors}
    !insertmacro fail "Windows could not finish creating shortcuts. Close Freehand Desktop and retry."
  ${EndIf}
SectionEnd

Section Uninstall
  ClearErrors
  Delete "$INSTDIR\${APP}"
  ${If} ${Errors}
    !insertmacro fail "Close Freehand Desktop before uninstalling."
  ${EndIf}
  Delete "$DESKTOP\${LINK}.lnk"
  Delete "$SMPROGRAMS\${LINK}.lnk"
  Delete "$INSTDIR\freehand.png"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\LICENSE.FreeHand"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
!ifndef SMOKE
  SetRegView 64
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\Freehand.Desktop"
!endif
  DetailPrint "Ubuntu, Linux runtime, conversations and projects were kept."
SectionEnd
