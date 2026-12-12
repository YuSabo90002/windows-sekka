# windows-sekka のインストール

[English version](install.en.md)

## 入れ方

対象は Windows 11 の x64。64 ビットのアプリは x64 の TIP が、32 ビットのアプリは同じ setup.exe が入れる
x86 の TIP が受け持つ。メモ帳・Edge・32 ビットのアプリ・ストアアプリで使える。Arm64 などほかの
アーキテクチャには対応しない。VC++ の再頒布可能パッケージ（Visual C++ Redistributable）は要らない。

1. リリースのページ <https://github.com/YuSabo90002/windows-sekka/releases> から、インストーラ
   `sekka-<版>-setup.exe`（`v0.1.0` なら `sekka-0.1.0-setup.exe`）と `SHA256SUMS` の2つを取る。
2. PowerShell で、取ったインストーラの SHA-256 を出し、`SHA256SUMS` の値と比べる。

   ```powershell
   Get-FileHash .\sekka-0.1.0-setup.exe -Algorithm SHA256
   Get-Content .\SHA256SUMS
   ```

   `Get-FileHash` の `Hash` の値と、`SHA256SUMS` のそのファイルの行の16進の値が一致すればよい
   （大文字と小文字の違いは無視する）。一致しないときは実行せずに消し、取り直す。
3. setup.exe を実行する。setup.exe と中のファイルは未署名なので、ダウンロードや実行のときに警告が
   出ることがある。そのときは「[未署名であることと警告](#未署名であることと警告)」の手順で、そのファイルに
   ついてだけ越える。管理者の権限で動くので、ユーザー アカウント制御（UAC）の確認が出たら許可する。
4. ライセンス（GPL-3.0-or-later）に同意して「インストール」を押す。

setup.exe は次のことをする。

- `C:\Program Files\Sekka` に x64 の TIP・辞書サーバ（`sekka-server.exe`）・設定のダイアログ
  （`sekka-settings.exe`）・マスター辞書（`master-dict.db`）・`LICENSE`・`DICTIONARY` を、
  `C:\Program Files (x86)\Sekka` に 32 ビットのアプリ用の x86 の TIP を置き、2つの TIP を登録する。
  既定の入力方式は変えない。
- setup.exe を実行した利用者の入力方式の一覧に Sekka を足す。ほかの利用者は、設定 → 時刻と言語 →
  言語と地域 → 日本語 → 言語のオプション → キーボードの追加 で Sekka を足す。
- サインインのときに辞書サーバを起こすよう登録し、最後に辞書サーバを起こす。
- スタートメニューに「Sekka の設定」（設定のダイアログ）を置く。

終わりの画面の案内のとおり、入力方式の一覧に Sekka が出ないときはサインインし直す。アプリを開いてから
`Win+Space` で Sekka を選ぶ。

新しい版に上げるときは、入れたまま新しい版の setup.exe を実行する。ユーザー辞書と設定はそのまま残る。
アプリが読み込んでいる TIP があれば、終わりに再起動を求められる。

辞書サーバにつながらないとき（サインインの直後で辞書サーバがまだ起きていないときなど）は、打った英字が
そのまま入り、入力位置の近くに「Sekka: 辞書サーバにつながりません（英字をそのまま入力しています）」が
約5秒出る。次の打鍵で TIP が辞書サーバを起こす（ストアアプリの TIP は起こさないので、ほかのアプリで
打つか、辞書サーバが起きるのを待つ）。

## 消し方

設定 → アプリ → インストールされているアプリ で「Sekka」の「…」→「アンインストール」を選び、確認に
「はい」と答える。Sekka を使っているアプリが開いていてもよい。入力方式の一覧から Sekka が外れ、
`C:\Program Files\Sekka`・`C:\Program Files (x86)\Sekka` のファイルとスタートメニューの「Sekka の設定」が
消える。アプリが読み込んでいる（使用中の）TIP の DLL は再起動のときに消え、そのときは終わりに再起動を
求められる。

ユーザー辞書と設定（`%APPDATA%\Sekka` の `user-dict.db`・`config.json`）は消さずに残る。入れ直すと
そのまま使われる。要らなければ、アンインストールの後に `%APPDATA%\Sekka` のフォルダを手で消す。

## 未署名であることと警告

setup.exe と、その中の TIP の DLL・exe は、コード署名をしていない（未署名）。そのため Windows は
ダウンロードや実行のときに警告を出すことがある。警告は、下の手順でそのファイルについてだけ越える。
Windows のセキュリティの機能（SmartScreen・Smart App Control・Microsoft Defender）の設定は変えない。
越える前に、「[入れ方](#入れ方)」の手順 2 でファイルの SHA-256 が `SHA256SUMS` と一致することを確かめる。

署名は SignPath Foundation に申し込む予定である（審査に通るかはまだ分からない）。

### SmartScreen

- ダウンロードのときに Edge が「一般的にダウンロードされていません」などの警告を出したら、ダウンロードの
  一覧のそのファイルの「…」→「保存」→「詳細表示」→「保持する」を選ぶ。
- setup.exe を実行したときに「Windows によって PC が保護されました」（Microsoft Defender SmartScreen）が
  出たら、「詳細情報」を押し、出てきた「実行」を押す。これはこの setup.exe を1回実行するだけで、ほかの
  ファイルには効かない。

### Smart App Control

Smart App Control が有効な環境では、未署名の setup.exe は実行を止められる。Smart App Control には
ファイルごとに越える方法が無いので、有効な環境では今の版を入れられない（署名の後に対応する予定）。
Sekka のために Smart App Control の設定を変えることは勧めない。Smart App Control の状態は Windows
セキュリティの「アプリとブラウザーの制御」で見られる。
