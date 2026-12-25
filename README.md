<div align="center">

<img src="assets/sekka.svg" width="112" alt="Sekka">

# windows-sekka

### 日本語入力に、モードはいらない。

[English version](README.en.md)

<img src="docs/demo.svg" width="760" alt="Neko、ga、PC/no、Ue、de、neTeru. を、それぞれ Ctrl-J で変換して「猫がPCの上で寝てる。」と打つ様子">

</div>

Kiyoka Nishiyama 作の [Sekka](https://github.com/kiyoka/sekka)（石火）の打ち方を、Windows 11 で
使うための入力メソッドです。

## こう打ちます

日本語も英語も、切り替えずにそのまま打ちます。日本語にしたいところで Ctrl-J を押すだけです。

- **モードが無い。** 「いま、日本語入力だっけ？」と確かめることがなくなります。`PC` のような英字は、打った
  とおりに入ります。
- **大文字で漢字になる。** 漢字にしたい語は最初の文字を、送り仮名のある語は送り仮名の始まりを大文字にします。

  | 打鍵 | 結果 |
  |---|---|
  | `kanji` Ctrl-J | かんじ |
  | `Kanji` Ctrl-J | 漢字 |
  | `kanJi` Ctrl-J | 感じ |

- **区切りは自分で決める。** 語ごとに変換するので、変換の後で文節を直すことがありません。
- **打ち間違えても見つかる。** `Nihogno` と打っても「日本語」が出ます。

続きは [Sekka の使い方](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md) にあります。

## 入れ方

リリースのページ <https://github.com/YuSabo90002/windows-sekka/releases> から、インストーラ
`sekka-<版>-setup.exe` と `SHA256SUMS` の2つを取ります。PowerShell の `Get-FileHash` で出したインストーラの
SHA-256 が `SHA256SUMS` の値と一致することを確かめてから、setup.exe を実行してください。手順・未署名であることの
警告の越え方・消し方は [docs/install.md](docs/install.md) にあります。

## 文書

- [インストール](docs/install.md): 入れ方・消し方・未署名であることと警告（SmartScreen・Smart App Control）
- [操作](docs/usage.md): 基本の打ち方・Windows での見え方
- [設定](docs/settings.md): 設定のダイアログ・設定ファイル・キーの書き方
- [手確認の手順書](docs/manual-check.md): 仮想環境で手で確かめる手順と記録欄
- [変更点](CHANGELOG.md): 版ごとの変更点

どの版の Sekka でも同じ操作は、libsekka の [Sekka の使い方](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md) にまとめてあります。

## Sekka のリポジトリ

| リポジトリ | 使うところ |
|---|---|
| [fcitx5-sekka](https://github.com/YuSabo90002/fcitx5-sekka) | Linux の fcitx5 |
| [ibus-sekka](https://github.com/YuSabo90002/ibus-sekka) | Linux の IBus（Ubuntu・Fedora の GNOME など） |
| [windows-sekka](https://github.com/YuSabo90002/windows-sekka) | Windows |
| [libsekka](https://github.com/YuSabo90002/libsekka) | 上の3つが使う変換ライブラリ |

## ライセンス

GPL-3.0-or-later です。詳細は [LICENSE](LICENSE) にあります。

setup.exe が入れるマスター辞書 `master-dict.db` は、辞書データ SKK-JISYO.L
（<https://github.com/skk-dev/dict>、コミットは `installer/master-dict.sh` で固定）から生成した派生物で、
SKK-JISYO.L と同じ GPL-2.0-or-later で配ります。辞書の出典・ライセンス・コミット・SHA256 は
[DICTIONARY](DICTIONARY) にあります。setup.exe は `LICENSE` と `DICTIONARY` を `C:\Program Files\Sekka` に入れます。
