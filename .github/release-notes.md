windows-sekka is the Windows version of Sekka, a modeless romaji kana-kanji input method: a text input processor (TIP) for the Text Services Framework, a per-user dictionary server, a settings dialog and the master dictionary generated from SKK-JISYO.L.

## Attachments

| File | Contents |
|---|---|
| `sekka-<version>-setup.exe` | The installer (Inno Setup). It installs the x64 TIP, the dictionary server, the settings dialog, the master dictionary and the license notices in `Program Files\Sekka`, and the x86 TIP in `Program Files (x86)\Sekka`. |
| `SHA256SUMS` | The SHA-256 of the installer, in the output format of `sha256sum`. |

## Supported systems

Windows 11 on x64. The x64 TIP serves 64-bit applications, and the x86 TIP, installed by the same setup.exe, serves 32-bit applications. Other architectures (including Arm64) are not supported.

Check the download against the attached `SHA256SUMS` before installing, for example in PowerShell:

```powershell
Get-FileHash .\sekka-<version>-setup.exe -Algorithm SHA256
```

The hash must match the value in `SHA256SUMS` (letter case aside).

## Unsigned binaries

The installer and the binaries in it are not code-signed. Windows may warn about the download or about running setup.exe. The section "Unsigned binaries and warnings" of docs/install.en.md (https://github.com/YuSabo90002/windows-sekka/blob/master/docs/install.en.md#unsigned-binaries-and-warnings) describes how to get past the warning for this file only, and why the installer cannot be used where Smart App Control is on.

## License

windows-sekka is licensed under GPL-3.0-or-later (see `LICENSE`).

The master dictionary (`master-dict.db`) is generated from SKK-JISYO.L of the SKK dictionaries (https://github.com/skk-dev/dict), at the commit pinned in `installer/master-dict.sh`, by the sekka-dict-tool of the published libsekka (https://github.com/YuSabo90002/libsekka). It is a derived work of SKK-JISYO.L and is distributed under the same license, GPL-2.0-or-later (see `DICTIONARY`). The installer puts `LICENSE` and `DICTIONARY` next to the installed binaries.
