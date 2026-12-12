# Installing windows-sekka

[日本語版 / Japanese version](install.md)

## Installation

Windows 11 on x64 is supported. 64-bit applications are served by the x64 TIP, and 32-bit
applications by the x86 TIP, which the same setup.exe installs. Sekka works in Notepad, Edge,
32-bit applications and Store apps. Other architectures (including Arm64) are not supported. The
Visual C++ Redistributable is not needed.

1. From the releases page <https://github.com/YuSabo90002/windows-sekka/releases>, download the
   two files: the installer `sekka-<version>-setup.exe` (`sekka-0.1.0-setup.exe` for `v0.1.0`)
   and `SHA256SUMS`.
2. In PowerShell, compute the SHA-256 of the downloaded installer and compare it with the value in
   `SHA256SUMS`.

   ```powershell
   Get-FileHash .\sekka-0.1.0-setup.exe -Algorithm SHA256
   Get-Content .\SHA256SUMS
   ```

   The `Hash` value of `Get-FileHash` must match the hexadecimal value on the line of that file in
   `SHA256SUMS` (letter case aside). If it does not match, do not run the file; delete it and
   download it again.
3. Run setup.exe. Neither setup.exe nor the files in it are signed, so Windows may warn when you
   download or run it. Get past the warning for this file only, as described in
   "[Unsigned binaries and warnings](#unsigned-binaries-and-warnings)". Setup runs with
   administrator rights, so allow it when User Account Control (UAC) asks.
4. Accept the license (GPL-3.0-or-later) and click Install.

setup.exe does the following:

- It puts the x64 TIP, the dictionary server (`sekka-server.exe`), the settings dialog
  (`sekka-settings.exe`), the master dictionary (`master-dict.db`), `LICENSE` and `DICTIONARY` in
  `C:\Program Files\Sekka`, and the x86 TIP for 32-bit applications in
  `C:\Program Files (x86)\Sekka`, and registers the two TIPs. It does not change the default input
  method.
- It adds Sekka to the input method list of the user who ran setup.exe. Other users add Sekka in
  Settings → Time & language → Language & region → Japanese → Language options → Add a keyboard.
- It registers the dictionary server to start when you sign in, and starts the server at the end.
- It adds "Sekka の設定" (the settings dialog) to the Start menu.

As the last page of the installer says, if Sekka does not appear in the input method list, sign
out and sign in again. Open an application, then choose Sekka with `Win+Space`.

To upgrade, run the setup.exe of the new version over the installed one. The user dictionary and
the settings stay as they are. If an application has loaded the TIP, setup asks for a restart at
the end.

When the TIP cannot reach the dictionary server (for example, right after signing in, before the
server has started), the typed letters go in as they are, and the notice "Sekka:
辞書サーバにつながりません（英字をそのまま入力しています）" (cannot reach the dictionary server; typing
letters as they are) appears near the input position for about 5 seconds. The TIP starts the
server on the next keystroke (the TIP in a Store app does not, so type in another application or
wait for the server to start).

## Uninstallation

In Settings → Apps → Installed apps, choose "…" → Uninstall for "Sekka" and confirm with Yes.
Applications that use Sekka may stay open. Sekka is removed from the input method list, and the
files in `C:\Program Files\Sekka` and `C:\Program Files (x86)\Sekka` and the "Sekka の設定" entry in
the Start menu are removed. A TIP DLL that an application has loaded (in use) is removed at the
next restart, and in that case uninstall asks for a restart at the end.

The user dictionary and the settings (`user-dict.db` and `config.json` in `%APPDATA%\Sekka`) are
not removed. A later installation uses them again. If you do not need them, delete the
`%APPDATA%\Sekka` folder by hand after uninstalling.

## Unsigned binaries and warnings

setup.exe and the TIP DLLs and executables in it are not code-signed (they are unsigned). Windows
may therefore warn when you download or run it. Get past a warning for this file only, as
described below. Do not change the settings of the Windows security features (SmartScreen, Smart
App Control, Microsoft Defender). Before you get past a warning, check that the SHA-256 of the file
matches `SHA256SUMS`, as in step 2 of "[Installation](#installation)".

Code signing will be applied for at the SignPath Foundation (whether it will be accepted is not
known yet).

### SmartScreen

- If Edge warns when you download the file (for example, that it "isn't commonly downloaded"),
  choose "…" → Keep → Show more → Keep anyway for that file in the download list.
- If "Windows protected your PC" (Microsoft Defender SmartScreen) appears when you run setup.exe,
  click "More info", then click "Run anyway". This runs this setup.exe once and has no effect on
  any other file.

### Smart App Control

Where Smart App Control is on, it blocks the unsigned setup.exe. Smart App Control offers no way
past its block for a single file, so the current version cannot be installed where Smart App
Control is on (this is planned to be addressed once the files are signed). We do not recommend
changing the Smart App Control setting for Sekka. You can see the state of Smart App Control under
"App & browser control" in Windows Security.
