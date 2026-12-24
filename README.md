<p align="center"><img src="assets/sekka.svg" width="128" alt="Sekka"></p>

# windows-sekka

Windows で [Sekka](https://github.com/kiyoka/sekka)（石火）の入力方式を使うための日本語入力方式。
Text Services Framework（TSF）のテキストサービス（TIP）・利用者ごとに1つの辞書サーバ・設定のダイアログと、
SKK-JISYO.L から作ったマスター辞書からなる。

変換エンジンは [libsekka](https://github.com/YuSabo90002/libsekka) を用いる。変換の結果は Linux 版の
[fcitx5-sekka](https://github.com/YuSabo90002/fcitx5-sekka) と同じ。

[English version](README.en.md)

## Sekka のリポジトリ

| リポジトリ | 使うところ |
|---|---|
| [fcitx5-sekka](https://github.com/YuSabo90002/fcitx5-sekka) | Linux の fcitx5 |
| [ibus-sekka](https://github.com/YuSabo90002/ibus-sekka) | Linux の IBus（Ubuntu・Fedora の GNOME など） |
| [windows-sekka](https://github.com/YuSabo90002/windows-sekka) | Windows |
| [libsekka](https://github.com/YuSabo90002/libsekka) | 上の3つが使う変換ライブラリ |

## 入れ方

リリースのページ <https://github.com/YuSabo90002/windows-sekka/releases> から、インストーラ
`sekka-<版>-setup.exe` と `SHA256SUMS` の2つを取る。PowerShell の `Get-FileHash` で出したインストーラの
SHA-256 が `SHA256SUMS` の値と一致することを確かめてから、setup.exe を実行する。手順・未署名であることの
警告の越え方・消し方は [docs/install.md](docs/install.md) にある。

## 文書

- [インストール](docs/install.md): 入れ方・消し方・未署名であることと警告（SmartScreen・Smart App Control）
- [操作](docs/usage.md): 基本の打ち方・Windows での見え方
- [設定](docs/settings.md): 設定のダイアログ・設定ファイル・キーの書き方
- [手確認の手順書](docs/manual-check.md): 仮想環境で手で確かめる手順と記録欄
- [変更点](CHANGELOG.md): 版ごとの変更点

どの版の Sekka でも同じ操作は、libsekka の [Sekka の使い方](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md) にまとめてある。

## ライセンス

GPL-3.0-or-later。詳細は [LICENSE](LICENSE)。

setup.exe が入れるマスター辞書 `master-dict.db` は、辞書データ SKK-JISYO.L
（<https://github.com/skk-dev/dict>、コミットは `installer/master-dict.sh` で固定）から生成した派生物で、
SKK-JISYO.L と同じ GPL-2.0-or-later で配る。辞書の出典・ライセンス・コミット・SHA256 は
[DICTIONARY](DICTIONARY) にある。setup.exe は `LICENSE` と `DICTIONARY` を `C:\Program Files\Sekka` に入れる。
