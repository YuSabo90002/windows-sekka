<p align="center"><img src="assets/sekka.svg" width="128" alt="Sekka"></p>

# windows-sekka

A Japanese input method for using the [Sekka](https://github.com/kiyoka/sekka) input style on
Windows. It consists of a text input processor (TIP) for the Text Services Framework (TSF), a
dictionary server (one per user), a settings dialog and a master dictionary generated from
SKK-JISYO.L.

The conversion engine is [libsekka](https://github.com/YuSabo90002/libsekka). Conversions give
the same results as [fcitx5-sekka](https://github.com/YuSabo90002/fcitx5-sekka), the Linux
version.

[日本語版 / Japanese version](README.md)

## Sekka repositories

| Repository | For |
|---|---|
| [fcitx5-sekka](https://github.com/YuSabo90002/fcitx5-sekka) | fcitx5 on Linux |
| [ibus-sekka](https://github.com/YuSabo90002/ibus-sekka) | IBus on Linux (GNOME on Ubuntu and Fedora, and others) |
| [windows-sekka](https://github.com/YuSabo90002/windows-sekka) | Windows |
| [libsekka](https://github.com/YuSabo90002/libsekka) | the conversion library the three above use |

## Installation

From the releases page <https://github.com/YuSabo90002/windows-sekka/releases>, download the two
files: the installer `sekka-<version>-setup.exe` and `SHA256SUMS`. Check with `Get-FileHash` in
PowerShell that the SHA-256 of the installer matches the value in `SHA256SUMS`, then run setup.exe.
The steps, how to get past the warnings about unsigned files and how to uninstall are in
[docs/install.en.md](docs/install.en.md).

## Documentation

- [Installation](docs/install.en.md): installing, uninstalling, unsigned binaries and warnings (SmartScreen, Smart App Control)
- [Usage](docs/usage.en.md): basic typing, how it looks on Windows
- [Configuration](docs/settings.en.md): the settings dialog, the settings file, how to write keys
- [Manual check procedure](docs/manual-check.md) (in Japanese): steps to check by hand in a virtual machine, with record fields
- [Changes](CHANGELOG.md): the changes of each version (in Japanese)

What works the same way in every version of Sekka is described in
[Using Sekka](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md) of libsekka.

## License

GPL-3.0-or-later; see [LICENSE](LICENSE).

The master dictionary `master-dict.db` installed by setup.exe is generated from the dictionary
data SKK-JISYO.L (<https://github.com/skk-dev/dict>, at the commit pinned in
`installer/master-dict.sh`). It is a derived work of SKK-JISYO.L and is distributed under the same
license, GPL-2.0-or-later. The source, license, commit and SHA256 of the dictionary are in
[DICTIONARY](DICTIONARY). setup.exe installs `LICENSE` and `DICTIONARY` in
`C:\Program Files\Sekka`.
