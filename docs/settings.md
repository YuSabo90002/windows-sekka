# windows-sekka の設定

[English version](settings.en.md)

Windows 版 Sekka の設定は、設定ファイル `%APPDATA%\Sekka\config.json` に入っている。設定のダイアログ
`sekka-settings.exe` で編集するか、ファイルを手で書く。項目は fcitx5-sekka と同じ8つで、名前と既定値も
同じ。

設定ファイルを読むのは辞書サーバ（`sekka-server.exe`）だけで、TIP（`sekka_tip.dll`）は読まない。TIP は
候補の配置などをサーバの応答で受け取る。ダイアログとサーバは、設定の値をログ・ほかのファイル・
ネットワークに出さない（ダイアログが書くのは `config.json` とその一時ファイルだけ）。

スタートメニューの「Sekka の設定」で設定のダイアログを開き、項目を変えて「保存」を押す。保存すると、
開いたままのアプリでも次の打鍵から効く（選択キーと候補の配置は次に開く候補ウィンドウから）。

## 項目と既定値

| 項目（ファイルの名前） | 意味 | 既定値 |
|---|---|---|
| 辞書のパス（`DictionaryPath`） | マスター辞書のファイル | 空（`sekka-server.exe` と同じフォルダの `master-dict.db`） |
| ユーザー辞書のパス（`UserDictionaryPath`） | ユーザー辞書のファイル | 空（`%APPDATA%\Sekka\user-dict.db`） |
| 変換キー（`TriggerKey`） | 変換するキーの一覧（1〜16個、どれを押しても変換する） | `["Control+j"]` |
| SandS（`SandS`） | Space を押している間は Space が Shift になる | `false`（OFF） |
| sticky shift のキー（`StickyShiftKey`） | このキーの次の英字1文字が大文字になる | 空（sticky shift は OFF） |
| ヒントのキー（`HintKey`） | 候補をほかの読みで絞り込むキー | `semicolon`（`;`） |
| 選択キー（`SelectionKeys`） | 候補ウィンドウで候補を選ぶキー（並びがラベルの順、文字数が1ページの件数） | `asdfjkl`（1ページ7件）。英小文字・数字・記号を1〜10文字の文字列で書ける（例 `1234567890`・`aoeuhtns`・`asdfjkl;`） |
| 候補の配置（`CandidateLayout`） | 候補ウィンドウの並び | `Vertical`（縦）。`Horizontal`（横）も選べる |

SandS・sticky shift・ヒントのキー・選択キー・候補の配置の振る舞いは fcitx5-sekka と同じ。詳しくは
fcitx5-sekka の docs/usage.md・docs/settings.md の次の節を見る。

- [SandS と sticky shift](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/docs/usage.md#sands-と-sticky-shift)
- [ヒントによる候補の絞り込み](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/docs/usage.md#ヒントによる候補の絞り込み)
- [設定](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/docs/settings.md#設定)

Windows で違うのは次のところ。

- SandS で Space だけを押して離したとき、空白は確定の文字として入る（TSF の IME は、一度受け取った
  キーの押下を後からアプリへ送り返せないため）。押しっぱなしでも空白は1つ。
- 候補の配置が横（`Horizontal`）でも、候補をクリックで選べる。候補と候補の間やページの表示の上を
  クリックしても何も選ばない。
- ヒントのキーを空にすると、ヒントの絞り込みは効かなくなる（空は正しい値で、知らせは出ない）。

## 設定のダイアログ（`sekka-settings.exe`）

### 起こし方

`sekka-settings.exe` は、GitHub Actions の run の artifact `windows-sekka-x64` に入っている。
`sekka-server.exe` と同じフォルダ（例: `C:\Program Files\Sekka\`）に置き、エクスプローラでダブルクリック
して直接起こす。登録は要らない。窓のタイトルは「Sekka の設定」。setup.exe（M027）で
入れると、スタートメニューの「Sekka の設定」から開ける（入口の exe は
`C:\Program Files\Sekka\sekka-settings.exe`）。置き方と入れ替えの順は手確認の手順書（[manual-check.md](manual-check.md) の
準備 10・11）にある。

開くと `config.json` を読んで各項目に出す。ファイルが無ければ既定値を出す。ファイルの中に不正な項目が
あれば、その項目を既定値で出し、結果の行に「config.json の ヒントのキー（HintKey） が正しくなかったので、
既定値で出しています。」のように出す。

### 各項目の編集

- **辞書のパス・ユーザー辞書のパス**: パスを書く。空なら既定の場所（上の表）。
- **変換キー**: 「キーを押して追加」を押してから、変換キーにしたいキーを押すと一覧に足される。一覧で
  選んで「削除」で消す。1〜16個。同じキーは2つ入らない。
- **SandS**: チェックで ON。
- **sticky shift のキー・ヒントのキー**: 「キーを押して設定」を押してから、そのキーを押す。「消す」で空
  （`なし` と出る）に戻す。どちらも修飾の無い記号のキーだけを受け付ける（英字・数字・Space や
  `Control+h` などは受け付けず、結果の行に理由が出る）。
- **選択キー**: 1行の入力欄に文字列で書く。英小文字・数字・記号（大文字とスペース以外）を1〜10文字、
  重ねずに書く（例 `asdfjkl`・`1234567890`・`aoeuhtns`・`asdfjkl;`）。正しくないと保存せず、結果の行に
  理由が出る。
- **候補の配置**: 縦か横を選ぶ。

### 「キーを押して設定」の捕捉

- ボタンを押した後に押したキーが、fcitx5 の書き方の名前（下の「キーの書き方」）で入る。Ctrl-O なら
  `Control+o`、`;` なら `semicolon`。
- Shift・Ctrl・Alt を単独で押している間は待ち続け、修飾と一緒に押したキーで決まる。
- 文字に含まれる Shift は名前に入らない（US 配列の Shift+`;` は `colon`、Shift+`1` は `exclam`）。英字に
  Shift だけを掛けたときは大文字（Shift+`a` は `A`）。
- やめるときは、ダイアログのほかの所をクリックする。Esc もキーとして取るので、Esc ではやめない。
- OS（Windows）が先に取るキーは受け付けない: Win キーとの組み合わせ、Win キーだけ、Alt+Tab（Alt+Shift+Tab
  などを含む）、Alt+Esc、Ctrl+Esc、Ctrl+Shift+Esc、Ctrl+Alt+Delete。押すと結果の行に「このキーは Windows
  が先に使うので設定できません。別のキーを押してください。」と出て、待ち続ける。Sekka で読めないキー
  （アプリケーションキーなど）も同じく受け付けない。

### 保存

- 「保存」は、不正な値があれば保存しない。例えば変換キーが空（全部削除した）のとき、結果の行に
  「変換キー（TriggerKey） が正しくないので保存しませんでした。変換キーは1つ以上、16個までです。」と出て、
  `config.json` は書き換わらない。
- 保存は、同じフォルダの一時ファイルに書いてから `config.json` と置き換える（フォルダが無ければ作る）。
  読む側は保存の前か後の完全な内容だけを見る。ダイアログを2つ開いて保存したときは、後の保存が勝つ。
- 保存できたら、ダイアログは辞書サーバに読み直しを頼み、結果を1行で出す。
  - 「保存しました。次の打鍵から効きます。」: サーバが読み直した。開いたままのアプリ（メモ帳など）でも、
    開き直さずに次の打鍵から新しい設定で動く。選択キーと候補の配置は次に開く候補ウィンドウから効く。
    入力の途中で保存したときは、プリエディットは残り、押している Space と sticky shift の待ちは捨てられる。
  - 「保存しました。辞書サーバが動いていないので、次に起きたときに読みます。」: サーバが動いていない。
    ダイアログはサーバを起こさない。次に打鍵して TIP がサーバを起こしたときに、サーバが新しい設定を読む。
  - 「保存しました。辞書サーバに読み直しを頼めませんでした（…）。次に辞書サーバが起きたときに読みます。」:
    サーバが応答しない・版が違うなど。括弧の中に理由が出る。
- 「閉じる」は保存せずに閉じる。

### 辞書のパスを変えたとき

辞書のパス・ユーザー辞書のパスを変えて保存すると、サーバは新しいパスの辞書を開き直し、次の打鍵から
新しい辞書で変換する。開き直しは打鍵を処理するのとは別のスレッドで行う。

新しいパスで辞書を開けないときは、前の辞書のまま変換を続け、知らせを出す。

- ダイアログの結果の行は「保存しました。次の打鍵から効きます。」に、サーバの知らせ（例:
  「Sekka: マスター辞書を開けませんでした（C:\…）。前の辞書のまま変換します。」）が続く。
- 接続中のアプリでは、次の打鍵で入力位置の近くのポップアップに同じ知らせが1回出る。

パスを直して（または空に戻して）保存すると、知らせは消える。

## 設定ファイル（`%APPDATA%\Sekka\config.json`）

### 形

UTF-8 の JSON のオブジェクトで、名前は fcitx5-sekka の設定のキーと同じ。ダイアログが書くのは次の形
（値は既定値）:

```json
{
  "DictionaryPath": "",
  "UserDictionaryPath": "",
  "TriggerKey": ["Control+j"],
  "SandS": false,
  "StickyShiftKey": "",
  "HintKey": "semicolon",
  "SelectionKeys": "asdfjkl",
  "CandidateLayout": "Vertical"
}
```

| 名前 | 型 | 正しい値 |
|---|---|---|
| `DictionaryPath`・`UserDictionaryPath` | 文字列 | 任意のパス（空は既定の場所）。日本語や空白を含んでもよい。JSON では `\` を `\\` と書く |
| `TriggerKey` | 文字列の配列 | 1〜16個のキー。どれも読めるキーの文字列で、空文字列は入れない |
| `SandS` | 真偽値 | `true` か `false` |
| `StickyShiftKey`・`HintKey` | 文字列 | 空（無し）か、修飾の無い記号のキー（libsekka が受け付けるもの） |
| `SelectionKeys` | 文字列 | 英小文字・数字・記号（大文字とスペース以外）を1〜10文字、重ねずに（libsekka が受け付けるもの） |
| `CandidateLayout` | 文字列 | `Vertical` か `Horizontal` |

ファイルが無いときは全項目が既定値で、知らせは出ない。ダイアログで保存すると作られる。

### 手で書くときの規則

- 文字コードは UTF-8。先頭に BOM があってもよい。
- 知らない名前は無視する（知らせない）。
- 書いていない項目は既定値になる（知らせない）。
- 不正な項目（型が違う、読めないキーの文字列、範囲外の選択肢、大文字やスペースを含む選択キーなど）は、その項目だけ既定値に戻る。ほかの
  項目は書いたとおりに効く。
- 壊れた JSON（0 バイト、JSON として読めない、オブジェクトでない）は、全項目が既定値になる。
- 不正な項目や壊れた JSON があると、接続中のアプリの次の打鍵で、入力位置の近くのポップアップに日本語の
  1行の知らせが1回出る。例:
  - 「Sekka: 設定（config.json）の HintKey・SelectionKeys が正しくないので既定値を使っています」
  - 「Sekka: 設定（config.json）を読めないので、すべて既定値を使っています」

  同じ知らせは直すまで繰り返さない。辞書を開けない知らせと重なったときは1行につながる。
- パスは書いた時点では確かめない。開けないことは辞書を開くときに分かり、上の「辞書のパスを変えたとき」
  と同じ知らせが出る（サーバの起動時に開けなければ、前の辞書が無いので「漢字に変換できません。」と出る）。
- 手で書いた後は、サーバに読み直させる。ダイアログを起こして「保存」するか、タスク マネージャーで
  `sekka-server.exe` を終了させて次の打鍵で起こし直す。ダイアログの「保存」は画面の値を書くので、
  ダイアログを開いた後にファイルを手で書き換えたときは、ダイアログを開き直してから保存する。

### キーの書き方

キーは fcitx5 と同じ書き方で書く。

- 修飾は `Control`・`Alt`・`Shift`・`Super` を、この順で `+` でつなぎ、最後にキーの名前を1つ置く。
  例: `Control+j`、`Shift+space`、`Control+Alt+Shift+J`。
- キーの名前は xkb の名前で、大文字と小文字を区別する: 英字 `a`〜`z`・`A`〜`Z`、数字 `0`〜`9`、
  記号 `semicolon`（`;`）・`colon`（`:`）・`comma`・`period`・`slash` など、`space`・`Return`・`Tab`・
  `Escape`・`BackSpace`・`Delete`・`Home`・`End`・`Prior`・`Next`・`Left` など、`F1`〜`F24`。印字できる
  1文字（`;` は `semicolon` と同じ）や、`U` とコードポイントの16進（`U3042`）でも書ける。
- 修飾の名前を略したもの（`Ctrl+j`）、小文字で書いたもの（`control+j`・`return`）、知らない名前は
  読めないキーで、不正な値になる。
- 変換キーでは `Control+j` と `Control+J` は同じキーとして働く。

### PowerShell での書き方の例

```powershell
# 中身を見る
Get-Content "$env:APPDATA\Sekka\config.json"

# 変換キーを Ctrl-J と Ctrl-O の2つにし、SandS を ON にする（書いていない項目は既定値）
New-Item -ItemType Directory -Force "$env:APPDATA\Sekka" | Out-Null
Set-Content -Encoding utf8 -Path "$env:APPDATA\Sekka\config.json" -Value '{"TriggerKey": ["Control+j", "Control+o"], "SandS": true}'

# 既定値に戻す（ファイルを消す）
Remove-Item "$env:APPDATA\Sekka\config.json"
```

Windows PowerShell 5.1 の `-Encoding utf8` は BOM 付きの UTF-8 で書くが、BOM 付きでも読める。

## サーバの読み方のまとめ

- サーバは起動したときと、ダイアログから読み直しを頼まれたときに `config.json` を読む。
- 読み直しでは、接続中のすべてのアプリの入力に新しい設定を当て直す（fcitx5-sekka の設定の再読み込みと
  同じ）。辞書のパスが変わっていれば辞書を開き直す。
- サーバをコマンドラインの `--master-dict`・`--user-dict` で起こしたときは、そちらが設定の辞書のパスより
  優先される。`--settings PATH` で `%APPDATA%\Sekka\config.json` の代わりのファイルを読む（テスト用。
  TIP が起こすサーバは引数なし）。
