; SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
;
; SPDX-License-Identifier: GPL-3.0-or-later
;
; The Sekka installer (Inno Setup 6). One 64-bit setup.exe puts the x64 TIP,
; the dictionary server, the settings dialog, the master dictionary and the
; notices in Program Files\Sekka, and the x86 TIP in Program Files (x86)\Sekka:
; the places the TIPs and the server look for each other. The x64 TIP starts
; the sekka-server.exe next to it, the x86 TIP the one in
; %ProgramW6432%\Sekka, and the server opens the master-dict.db next to it.
;
; The CI passes every source folder and the version on the command line:
;   ISCC.exe /DAppVersion=<windows-sekka version> /DSourceDir=<windows-sekka>
;     /DBinDir=<x64 release folder> /DX86Dir=<x86 release folder>
;     /DDictDir=<folder with master-dict.db> installer\sekka.iss
;
; TSF registration is the TIP's own DllRegisterServer (regserver) and
; InstallLayoutOrTip (sekka-server.exe --add-profile) only; this script writes
; no TSF registry key. It downloads nothing: everything is in setup.exe.

#ifndef AppVersion
  #error Pass /DAppVersion=<the windows-sekka version>
#endif
#ifndef SourceDir
  #error Pass /DSourceDir=<the windows-sekka folder>
#endif
#ifndef BinDir
  #error Pass /DBinDir=<the x64 release folder>
#endif
#ifndef X86Dir
  #error Pass /DX86Dir=<the x86 release folder>
#endif
#ifndef DictDir
  #error Pass /DDictDir=<the folder with master-dict.db>
#endif

[Setup]
; Fixed for good: Windows tells installs of Sekka apart by it.
AppId={{1252DF7D-78EE-4685-AFA6-6C68BBC663EB}
AppName=Sekka
AppVersion={#AppVersion}
; The TIPs look for the server in this folder, so it cannot move.
DefaultDirName={commonpf64}\Sekka
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile={#SourceDir}\LICENSE
OutputBaseFilename=sekka-{#AppVersion}-setup
; Applications with the TIP loaded keep running; a TIP in use is replaced at
; the next restart.
CloseApplications=no
UninstallDisplayName=Sekka
; The Sekka icon for setup.exe, and for Sekka in the list of installed apps
; (taken from the settings executable, which carries the same icon).
SetupIconFile={#SourceDir}\assets\sekka.ico
UninstallDisplayIcon={app}\sekka-settings.exe

[Languages]
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[Messages]
FinishedLabel=[name] のインストールが完了しました。入力方式の一覧に Sekka が出ないときは、サインインし直してください。Sekka は Win+Space で選びます。
FinishedLabelNoIcons=[name] のインストールが完了しました。入力方式の一覧に Sekka が出ないときは、サインインし直してください。Sekka は Win+Space で選びます。

[Files]
Source: "{#BinDir}\sekka_tip.dll"; DestDir: "{app}"; Flags: regserver restartreplace uninsrestartdelete ignoreversion
Source: "{#BinDir}\sekka-server.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\sekka-settings.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#DictDir}\master-dict.db"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\DICTIONARY"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#X86Dir}\sekka_tip.dll"; DestDir: "{commonpf32}\Sekka"; Flags: 32bit regserver restartreplace uninsrestartdelete ignoreversion

[Registry]
; The server starts at every sign-in, as the user who signs in.
Root: HKLM64; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Sekka"; ValueData: """{app}\sekka-server.exe"""; Flags: uninsdeletevalue

[Icons]
; Runs as the user who opens it, and writes that user's settings.
Name: "{autoprograms}\Sekka の設定"; Filename: "{app}\sekka-settings.exe"

[Run]
; InstallLayoutOrTip adds Sekka to the input methods of the user whose token
; runs it, so it runs as the user who started setup, not as the administrator.
Filename: "{app}\sekka-server.exe"; Parameters: "--add-profile"; Flags: runasoriginaluser runhidden waituntilterminated
; Start the server now; later sign-ins start it from the Run key.
Filename: "{app}\sekka-server.exe"; Flags: runasoriginaluser nowait runhidden

[UninstallRun]
; These run in this order, before the files are deleted and before the TIPs'
; DllUnregisterServer. Their exit codes are ignored: whatever --stop answers,
; taskkill follows. --stop asks the user's server to save the user dictionary
; and exit (it waits up to 5 seconds); taskkill then ends any server left,
; such as one of an older protocol that refuses --stop, one that did not
; answer, or one of another user. The user's data folder is never deleted.
Filename: "{app}\sekka-server.exe"; Parameters: "--remove-profile"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveProfile"
Filename: "{app}\sekka-server.exe"; Parameters: "--stop"; Flags: runhidden waituntilterminated; RunOnceId: "StopServer"
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM sekka-server.exe"; Flags: runhidden waituntilterminated; RunOnceId: "KillServer"

[Code]
// Before files are replaced on a reinstall or an update: stop the server the
// same way as on uninstall (--stop, then taskkill whatever its result), so
// the server exe and the master dictionary can be replaced now. A TIP DLL
// that an application has loaded is replaced at the next restart
// (restartreplace), and setup then asks for a restart.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Server: String;
  ResultCode: Integer;
begin
  Result := '';
  Server := ExpandConstant('{app}\sekka-server.exe');
  if FileExists(Server) then
  begin
    Exec(Server, '--stop', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM sekka-server.exe', '',
      SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
end;
