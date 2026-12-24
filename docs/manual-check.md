# windows-sekka 手確認の手順書（仮想環境）

Windows 版 Sekka（TIP の `sekka_tip.dll` と辞書サーバの `sekka-server.exe`）を、Windows 11 / x64
の仮想環境で手で確かめる手順と、その記録欄。メモ帳・Edge・入力方式の一覧での動きは自動テストでは
確かめられないので、この手順書の表の各行を作者が手で確かめ、末尾の記録欄に結果を書く。記録欄は
PR にも貼る。

M023〜M026 にはインストーラが無く、TIP とサーバを手で置いて `regsvr32` で登録し、Linux で作った
`master-dict.db` を手で置いていた。M027 からは Inno Setup の setup.exe（`sekka-0.1.0-setup.exe`）で入れる
（準備 2〜5）。表示属性（入力中と変換対象で違う下線）・候補ウィンドウ・リアルタイムの
ガイドは M024 で足した（確かめるのは「M024 の確認の表」）。単語登録（Ctrl-R）の表示と、32 ビットの
アプリのための x86 の TIP は M025 で足した（確かめるのは「M025 の確認の表」）。M025 の途中で、
IMM32 互換の層（CUAS）で動く 32 ビットのアプリ（Notepad++ など）で Enter の確定の後の改行が届かない
不具合を直し、確かめに使う IMM32 の診断アプリ（準備 9）を足した（確かめるのは「M025 の IMM32 の確認の
表」）。今の直し（案B）は、CUAS の文脈でだけ、確定してから素通しするキーを本番段で食べて確定を書き、
元のキーを確定の結果の後ろに届くようアプリの窓へ返す。M026 の最初に、設定の
ダイアログより先に設定ファイルを手で書いて SandS を確かめる先行確認を足した（確かめるのは「M026 の
SandS の先行確認」）。設定ファイル（`%APPDATA%\Sekka\config.json`）と設定のダイアログ
（`sekka-settings.exe`）、SandS と sticky shift、候補ウィンドウの横並び、設定の不正な値の知らせは M026 で
足した（確かめるのは「M026 の確認の表」。準備 10・11）。M026 でパイプのプロトコルが版 4 になった。
インストーラ（設定のダイアログのスタートメニューの入口を含む）は M027 で足した。M027 の最初に、手で入れた版を
外して setup.exe で入れ直す先行確認を足した（確かめるのは「M027 のインストーラの先行確認」）。setup.exe で
入れた版で、入れる・削除する・入れ直すと、M023〜M026 の表をメモ帳・Edge・Notepad++ の 32 ビット版・
ストアアプリで打ち直すのは「M027 の確認の表」。M027 でパイプのプロトコルが版 5 になった。
M028 で公開リポジトリ windows-sekka を立ち上げ、リリースのページ（タグ `v0.1.0`）に setup.exe と `SHA256SUMS` を
載せた。リリースのページから取って入れる流れを確かめるのは「M028 のリリースの確かめ」。

確認の表は milestone ごとに分けてある。「確認の表」（M023）の行は M024 でも同じ期待のまま残す
（M024 の変更で壊れていないことを確かめるときに使う）。M023・M024 の表は M025 でも同じ期待のまま
残す。

M023〜M026 の表と注に出てくる「準備 N」は、今の準備の同じ番号の節を指す。準備 2〜5・7・11 は M027 で
setup.exe で入れる形に書き直したので、M023〜M026 の表の、手で置く・`regsvr32` で登録する・HKCU の Run に
書く・ファイルを入れ替える手順は、M027 からは打たない（「M027 の確認の表」の前書き）。

## 準備

### 1. 仮想環境

- Windows 11 / x64 の仮想環境を用意する。Office は要らない。
- `Win+R` で `winver` を開き、ビルド番号（例: `26100.xxxx`）を控える。記録欄に書く。
- 既定の入力方式（Microsoft IME など）と、設定 → 時刻と言語 → 言語と地域 → 日本語 → 言語の
  オプション → キーボード に並ぶものを、登録の前に控えておく（`N5` の行で比べる）。

### 2. setup.exe を取る

- 確かめる PR の GitHub Actions の run を開き、`windows-sekka (Rust, Windows)` と
  `windows-sekka release and installer` のジョブが緑であることを確かめる。run の URL を控える（記録欄に書く）。
- その run の artifact `windows-sekka-setup` をダウンロードして展開する。中身は
  `sekka-<windows-sekka の版>-setup.exe`（いまは `sekka-0.1.0-setup.exe`）の1つ。x64 と x86 の TIP・サーバ・
  設定のダイアログ・マスター辞書・`LICENSE`・`DICTIONARY` は、すべてこの1つに入っている（同じ run で
  作ったものなので、TIP とサーバの版が揃う）。
- ダウンロードしたファイルに付く印（Mark of the Web）を外す。PowerShell で（展開した場所に合わせて
  パスを直す。例はダウンロードのフォルダの下に `windows-sekka-setup` として展開したとき）:

  ```powershell
  Get-ChildItem "$env:USERPROFILE\Downloads\windows-sekka-setup\*.exe" | Unblock-File
  ```

- 未署名のため（最初の公開リリース〔M028〕も未署名で、署名は公開の後に SignPath Foundation に申し込む。
  審査に通るかは分からない）、実行のときに SmartScreen（「Windows によって PC が保護されました」）が
  出うる。出たら「詳細情報」→「実行」で進む。Defender が隔離したときは、そこで止めて記録する。出た警告
  （SmartScreen・Defender、出なければ「出ない」）は記録欄に書く。
- 準備 9 の診断アプリ（`sekka-imm-probe.exe`）は setup.exe に入らないので、同じ run の artifact
  `windows-sekka-x86` から取る。それ以外の artifact（`windows-sekka-x64`・`windows-sekka-x86` の DLL と
  exe）は使わない（手で置かない）。
- VC++ の再頒布可能パッケージ（Visual C++ Redistributable）は要らない。`sekka_tip.dll` と
  `sekka-server.exe` は C ランタイムを静的にリンクしている（CI の `windows-sekka-release` ジョブが、
  `VCRUNTIME*` や `api-ms-win-crt-*` を import していたら落ちる）。

### 3. マスター辞書（setup.exe に入っている）

マスター辞書 `master-dict.db` は setup.exe に入っていて、`C:\Program Files\Sekka\` にサーバと並んで
置かれる（サーバは自分と同じフォルダの `master-dict.db` を開く）。手で作る・置くことはしない。

出どころ: ルート CI の `master-dict` ジョブ（`master dictionary for Windows (built on Linux)`、ubuntu）が、
固定のコミットの SKK-JISYO.L を取って SHA256 を確かめ、libsekka の `sekka-dict-tool` で `master-dict.db`
を作り（`windows-sekka/installer/master-dict.sh`）、artifact `sekka-master-dict` で Windows のジョブに渡す。
setup.exe はそれを同梱する。辞書の形式は OS に依らない。SKK-JISYO.L（GPL-2.0-or-later）の派生物としての
告知は、同じフォルダの `DICTIONARY` にある。

固定値は次のとおり。正は `fcitx5-sekka/cmake/FetchSkkJisyo.cmake` の `SEKKA_SKKJISYO_COMMIT`・
`SEKKA_SKKJISYO_SHA256` で、この写しが1文字でも違えば `tools/tests/test_windows_dictionary.py` が落ちる。

```text
COMMIT=14a1df7ec8f84410f5fb006978cf00878768150a
SHA256=c791f578d1b4040fce282db29bc22b2cc7ea46f83e269fab2e0fa779e2967e40
```

### 4. 前の版を外す

setup.exe で入れる前に、前に入れた版を外す。`%APPDATA%\Sekka`（ユーザー辞書の `user-dict.db` と設定の
`config.json`）は消さない（setup.exe で入れた版がそのまま使う）。PowerShell は管理者として開く（スタート →
`PowerShell` → 管理者として実行。UAC が切れている作者の WinBoat の環境では普通に開いても管理者で、
`$env:APPDATA` と HKCU は自分の利用者のものを指すので、この準備は全部この1つの PowerShell で打ってよい）。

まず、どの版が入っているかを見る:

```powershell
Test-Path "C:\Program Files\Sekka\unins000.exe"
Test-Path "C:\Program Files\Sekka"
Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka -ErrorAction SilentlyContinue
```

- 1行目が `True`: setup.exe で入れた版（M027 の wave 1 の setup.exe で入れた版。プロトコルは版 4）。A を行う。
- 1行目が `False` で、2行目が `True` か3行目に値が出る: 手で入れた版（M023〜M026 の `regsvr32` と HKCU の
  Run）。B を行う（「M027 のインストーラの先行確認」の準備 A を済ませていれば済んでいる）。
- どれも出なければ（`False`・`False`、3行目は何も出ない）、C の確かめだけを行う。

**A. setup.exe で入れた前の版を外す**

1. Sekka を使っているアプリ（メモ帳・Edge・Notepad++・ストアアプリ・設定のダイアログ）を閉じる。
2. サーバを止める（wave 1 の版の削除はサーバを止めないので、先に止める）:

   ```powershell
   Stop-Process -Name sekka-server -Force -ErrorAction SilentlyContinue
   ```

3. 設定 → アプリ → インストールされているアプリ で「Sekka」の「…」→「アンインストール」を選び、確認に
   「はい」。再起動を求められたら再起動する（求められなくても、再起動してから C に進む）。

**B. 手で入れた版（M023〜M026）を外す**

1. Sekka を使っているアプリと準備 9 の診断アプリを閉じる。
2. 次を打つ（HKCU の Run の値 `Sekka` を外し、x64 と x86 の TIP の登録を外す）:

   ```powershell
   Stop-Process -Name sekka-server -Force -ErrorAction SilentlyContinue
   Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka -ErrorAction SilentlyContinue
   regsvr32 /s /u "C:\Program Files\Sekka\sekka_tip.dll"
   & "$env:SystemRoot\SysWOW64\regsvr32.exe" /s /u "C:\Program Files (x86)\Sekka\sekka_tip.dll"
   ```

3. サインアウトしてサインインし直す（登録を外した後も、エクスプローラーなど動いているプロセスが TIP の
   DLL を掴んだままなので、そのままでは消せない）。
4. 置いたファイルをフォルダごと消す（診断アプリは置いたフォルダごと消してよい。残しても障らない）:

   ```powershell
   Stop-Process -Name sekka-server -Force -ErrorAction SilentlyContinue
   Remove-Item -Recurse -Force "C:\Program Files\Sekka", "C:\Program Files (x86)\Sekka" -ErrorAction SilentlyContinue
   ```

**C. 外れたことを確かめる**

```powershell
Test-Path "C:\Program Files\Sekka", "C:\Program Files (x86)\Sekka"
Get-ItemProperty -Path 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka -ErrorAction SilentlyContinue
Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka -ErrorAction SilentlyContinue
Get-Process sekka-server -ErrorAction SilentlyContinue
Test-Path "$env:APPDATA\Sekka"
```

出力が `False`・`False`（Sekka のフォルダが無い）、次の3つは何も出ない（Run の値もサーバも無い）、最後が
`True`（ユーザー辞書と設定は残る）であればよい。フォルダが残っていたら、`Remove-Item -Recurse -Force` で
消してから打ち直す（「使用中」で消せなければ、もう一度サインインし直す）。設定のキーボードの一覧と、
メモ帳の `Win+Space` の一覧に Sekka が無いことも見る。

### 5. 入れる・削除する・入れ直す

**入れる**: 準備 2 の setup.exe をダブルクリックで実行する。管理者の権限で動く（UAC が有効な環境では
管理者の確認が出て、許可すると進む。作者の環境は UAC が切れているので出ない）。画面は、ライセンス
（GPL-3.0-or-later。同意しないと進めない）→「インストール」→ 終わり。setup.exe がすることは次のとおり。

- `C:\Program Files\Sekka\` に `sekka_tip.dll`（x64 の TIP）・`sekka-server.exe`・`sekka-settings.exe`・
  `master-dict.db`・`LICENSE`・`DICTIONARY`（と削除に使う `unins000.exe`・`unins000.dat`）を、
  `C:\Program Files (x86)\Sekka\` に `sekka_tip.dll`（x86 の TIP、32 ビットのアプリ用）を置く。x86 の TIP は
  サーバに届かないとき `%ProgramW6432%\Sekka\sekka-server.exe`（`C:\Program Files\Sekka\sekka-server.exe`）を
  起こす。サーバは 64 ビットの1つだけで、32 ビットのアプリの TIP も同じサーバにつながる。
- 2つの TIP を 64 ビットと 32 ビットの `regsvr32` で登録する（`DllRegisterServer`。Sekka の COM のクラスの
  キーと、日本語の入力方式のプロファイル「Sekka」とそのカテゴリ。既定の入力方式は変えない）。x64 と x86 の
  TIP は同じ CLSID・同じプロファイルなので、入力方式の一覧の Sekka は1つ。
- setup.exe を起こした利用者の入力方式の一覧に Sekka を足す（その利用者の権限で
  `sekka-server.exe --add-profile`、`InstallLayoutOrTip`）。ほかの利用者は、設定 → 時刻と言語 → 言語と地域 →
  日本語 → 言語のオプション → キーボードの追加 で Sekka を足す。
- サインインのときにサーバを起こすよう、HKLM の Run に値 `Sekka` を登録し、最後にサーバを起こす（準備 7）。
- スタートメニューに「Sekka の設定」（`C:\Program Files\Sekka\sekka-settings.exe`）を置く（準備 10）。

終わりの画面には「入力方式の一覧に Sekka が出ないときは、サインインし直してください。」と出る。

**削除する**: 設定 → アプリ → インストールされているアプリ で「Sekka」の「…」→「アンインストール」を選び、
確認に「はい」。サーバが動いていても、Sekka を使っているアプリが開いていてもよい。削除は次の順に進む。

1. 入力方式の一覧から Sekka を外す（`sekka-server.exe --remove-profile`）。
2. サーバに停止を頼む（`sekka-server.exe --stop`）。サーバは処理中の打鍵を終え、ユーザー辞書を書き出して
   から終わる（最大 5 秒待つ）。
3. 残ったサーバを強制終了する（`taskkill /F /IM sekka-server.exe`。版の違う前のサーバや、応じなかった
   サーバ）。
4. ファイルを消し、TIP の登録を外す（`DllUnregisterServer`）。HKLM の Run の値とスタートメニューの
   「Sekka の設定」も消える。アプリが読み込んでいる（使用中の）TIP の DLL は再起動のときに消え、その
   ときは終わりに再起動を求められる。

`%APPDATA%\Sekka`（`user-dict.db`・`config.json`）は消さない。

**入れ直す**: 入れたまま、同じ setup.exe（または新しい版の setup.exe）を実行する。メモ帳などを開いた
まま・サーバが動いたままでよい。setup.exe は次の順に進む。

1. 入れてある `sekka-server.exe --stop` で停止を頼む。
2. `taskkill /F /IM sekka-server.exe` で残ったサーバを終わらせる。
3. ファイルを置き換える。サーバの exe と辞書はサーバが止まったので今置き換わる。アプリが読み込んでいる
   TIP の DLL だけ再起動のときに置き換わり、そのときは終わりに再起動を求められる。
4. `--add-profile` で入力方式に足す。
5. サーバを起こす。

`%APPDATA%\Sekka` はそのまま残る（登録した語も残る）。

**サーバを手で止める**: `--stop` は PowerShell で直接打つこともできる。サーバは画面を持たないので、
終了コードは `Start-Process` で取る:

```powershell
(Start-Process "C:\Program Files\Sekka\sekka-server.exe" -ArgumentList '--stop' -Wait -PassThru).ExitCode
```

`0` は止めた（または動いていなかった）、`3` はサーバが断った、`4` は 5 秒のうちに答えないか終わらなかった、
`2` は引数の誤り。`--stop` は強制終了しない。

### 6. 入力の確かめ方

- アプリを開いてから `Win+Space` で Sekka を選ぶ（アプリごとに選び直しが要ることがある）。
- プリエディット（未確定の文字）には下線が出る。ローマ字を打っている間（入力中）は点線、Ctrl-J の
  後の第1候補の表示中と選び直し中（変換対象）は太い実線（線の色と文字の色はアプリの既定）。アプリに
  よっては下線の描き方が違うので、見分けにくいときは Enter・Tab で確定されるか、Esc や BackSpace の
  振る舞いでも見分ける。
- `Ctrl-J` は変換キー（既定）。`kanji` などはそのとおりの大文字小文字で打つ（大文字は Shift を
  押しながら）。

### 7. ログオン時の起動（HKLM の Run）

辞書サーバは、サインインのときに起きているのが本筋である（ストアアプリの TIP はサーバを起こさない
ので、サインインの直後に最初にストアアプリで打つときに要る）。setup.exe が
`HKLM\Software\Microsoft\Windows\CurrentVersion\Run` に値 `Sekka`（`"C:\Program Files\Sekka\sekka-server.exe"`）
を登録するので、どの利用者もサインインすると、その利用者の権限でサーバが1つ起きる。手で登録する手順は
無い（M023〜M026 の HKCU の Run の暫定の登録は、準備 4 の B で `Remove-ItemProperty` で外す）。

確かめは管理者の PowerShell で（`-IncludeUserName` は管理者で打つ）:

```powershell
Get-ItemProperty -Path 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka | Select-Object -ExpandProperty Sekka
Get-Process sekka-server -IncludeUserName | Format-Table Id, UserName, Path
```

1行目の出力が `"C:\Program Files\Sekka\sekka-server.exe"`（二重引用符を含む）、2行目は自分の利用者名の
`sekka-server.exe` が1つ（Path は `C:\Program Files\Sekka\sekka-server.exe`）であればよい。

- サインインし直すと、サーバが引数なしで起き、ウィンドウは出ない（タスク マネージャーの詳細に
  `sekka-server.exe` が出る）。
- サインインの直後は、Windows が Run の起動を遅らせることがある。サーバが起きる前（タスク マネージャーの
  詳細に `sekka-server.exe` が出る前）に打った打鍵は、英字のまま入り、入力位置の近くに知らせ「Sekka:
  辞書サーバにつながりません（英字をそのまま入力しています）」が1回出る（黙って失敗しない）。
  `sekka-server.exe` が出てから打てば、最初の打鍵から変換できる。
- サーバは利用者ごとに1つだけ動く。TIP が起こしたサーバと Run で起きたサーバが重なっても、後から
  起きた方はすぐ終わり、1つのまま。

### 8. 32 ビットのアプリとストアアプリを用意する

- **Notepad++ の 32 ビット版**: Notepad++ 8.9.9.1 の 32-bit x86 版のインストーラを Notepad++ の公式の
  ダウンロードのページから取って入れる（64 ビット版や ARM64 版でなく、32-bit x86 の方）。起動して、
  タスク マネージャーの詳細のタブで、列の見出しを右クリック → 列の選択 で「プラットフォーム」
  （Windows のビルドによっては「アーキテクチャ」）の列を足し、`notepad++.exe` の行が 32 ビット
  （`x86`）と出ることを確かめる。結果を `M025-SC5-2` の行と記録欄に書く。
  続けて、Notepad++ の 設定 → 環境設定 → 入力補完 で「入力補完を有効にする」を外す（入力補完を切る）。
  有効だと、確定した語が先に入った後に補完の一覧が出て、続く Tab・Enter が補完の一覧の選択に使われ、
  タブ文字・改行が入らない。英字を直接打っても同じ Notepad++ の動きで、Sekka の不具合ではない。
- **ストアアプリ**: 次の順に試し、条件に当てはまる最初のものを「選んだストアアプリ」として M025 の表で
  使う。
  1. 付箋（Sticky Notes）のメモの本文
  2. フィードバック Hub の検索欄
  3. Microsoft Store の検索欄

  条件: Process Explorer（Sysinternals、Microsoft の Sysinternals のページから取る）を開き、列の見出しを
  右クリック → Select Columns → Process Image の `Integrity Level` を足して、そのアプリのプロセス
  （文字を打つウィンドウのプロセス）の `Integrity Level` 列が `AppContainer` と出ること。かつ、そのアプリで
  Sekka の変換ができる（打鍵表の `Kanji` + Ctrl-J・Enter で、その時の第1候補が入る）こと。この2つで
  LPAC（Less Privileged AppContainer）でないことも分かる: サーバのパイプは AppContainer には
  ALL APPLICATION PACKAGES（AC）だけを許すので、LPAC のアプリは TIP がサーバにつながれず、変換できない
  （英字のまま入り知らせが出る）。
  - 注: `ALL APPLICATION PACKAGES` はパイプの許可の側（ACL）の SID で、プロセスのトークンのグループには
    出ない。LPAC かどうかもトークンの属性で、Process Explorer のプロパティのグループの一覧では見分け
    られない。見分けは上の「`Integrity Level` 列と変換できること」で行う。

  選んだアプリの名前と `Integrity Level` 列の値、変換できたこと、試した順と、当てはまらなかったものの理由を
  記録欄に書く。どれも当てはまらなければ、その結果を記録欄に書いて止める（作者が先の進め方を判断する）。

### 9. IMM32 の診断アプリ

「M025 の IMM32 の確認の表」で、IMM32 で動く窓がどのキーと IME のメッセージを受けたかを見るのに使う。

- 準備 2 の CI の run の artifact `windows-sekka-x86` に、`sekka-imm-probe.exe`（x86 版）が入っている
  （setup.exe には入らない）。登録・インストールは要らない。好きなフォルダ（例: デスクトップの下に作ったフォルダ）に
  置いて、PowerShell で `Unblock-File` で印を外し（`Program Files` の外に置けば一般ユーザーの
  PowerShell でよい）、ダブルクリックで起こす。窓のタイトルは `Sekka IMM probe (x86)`。
- 同じアプリの x64 版が artifact `windows-sekka-x64` にもある（窓のタイトル `Sekka IMM probe (x64)`）。
  表で使うのは x86 版（32 ビットのアプリで Sekka の x86 の TIP が読み込まれる）。
- 窓を前面にして `Win+Space` で Sekka を選んでから打つ。
- 窓の読み方:
  - 1行目の `text: ` の後は、窓が受けた `WM_CHAR` の文字を受けた順に並べたもの。`<CR>` は Enter の
    改行（U+000D）、`<TAB>` は Tab（U+0009）、そのほかの制御文字は `<U+XXXX>`。
  - 2行目から下は、受けたメッセージの行で、新しいものが下（最後の40行）。1行の形は
    `<通し番号> <メッセージ名> <中身>`。
  - キーのメッセージは `vk=0xHH <VK の名前> scan=0xHH` で、離したときは後ろに ` up`、押し続けの
    繰り返しは ` repeat` が付く。`WM_KEYDOWN vk=0x0D VK_RETURN` は Enter が窓に届いたこと、
    `WM_KEYDOWN vk=0x09 VK_TAB` は Tab が届いたこと。`WM_KEYDOWN vk=0xE5 VK_PROCESSKEY` は、IME が
    Test 段でそのキーを取った（キーが `VK_PROCESSKEY` に置き換わり、窓にはそのキーとして届かない）こと。
    CUAS の文脈で Sekka が確定してから素通しするキー（プリエディットがあるときの Enter・Tab など）の
    押下にもこれが出る。案B ではその後に、確定の結果に続けて、Sekka が返した元のキーの `WM_KEYDOWN` と
    `WM_KEYUP` が1つずつ届く（`scan=` は押したキーと同じ値）。離したときの `WM_KEYUP vk=0xE5
    VK_PROCESSKEY … up` が出ることもある。
  - `WM_IME_COMPOSITION lparam=0x… GCS_RESULTSTR|…` のように `GCS_RESULTSTR` が立った行が確定の結果。
    その後に確定した文字の `WM_IME_CHAR ch=U+XXXX` と `WM_CHAR ch=U+XXXX` が続く。`GCS_COMPSTR` は
    未確定の文字の更新。
  - 文字のメッセージ（`WM_CHAR`・`WM_SYSCHAR`・`WM_IME_CHAR`）は `ch=U+XXXX` と、表示できればその文字。
    そのほかの `WM_IME_*` は `wparam=0x… lparam=0x…`。
- 診断アプリは受けたものを窓に出すだけで、ファイル・レジストリ・ネットワークには何も書かない。メッセージは
  すべて既定の処理（`DefWindowProcW`）に渡すので、IME の振る舞いは普通の IMM32 の窓と同じ。

### 10. 設定のダイアログと設定ファイル（M026）

「M026 の確認の表」で使う。設定ファイルの書き方と8項目は、設定の文書 `windows-sekka/docs/settings.md` に
ある。

- **PowerShell の権限**: 作者の仮想環境（WinBoat の Windows 11）は UAC が切れていて、PowerShell は
  管理者として開く。それでよい。UAC が切れていると、管理者の PowerShell も自分の利用者のまま動くので、
  `$env:APPDATA`（`%APPDATA%`）と HKCU は自分の利用者のものを指す。UAC が入っている普通の Windows では、
  設定ファイル（`$env:APPDATA`）を触るコマンドは一般ユーザーの PowerShell（管理者として実行しない）で
  打ち、`C:\Program Files` の下や HKLM を書き換える・ほかのプロセスの利用者を見るコマンド（`Remove-Item`・
  `Get-Process -IncludeUserName` など）は管理者の PowerShell で打つ。
- **置き方**: setup.exe が `C:\Program Files\Sekka\sekka-settings.exe` を置き、スタートメニューに
  「Sekka の設定」を作る（準備 5）。手で置かない。
- **起こし方**: スタート → すべてのアプリ → 「Sekka の設定」で開く。開いた利用者の権限で動き（管理者の
  確認は出ない）、その利用者の `%APPDATA%\Sekka\config.json` を読み書きする。窓のタイトルは「Sekka の設定」。
  M026 の表の「`sekka-settings.exe` を起こす」「ダイアログを起こす」も、M027 からはここから開く。
- **ダイアログの見方**: 上から 辞書のパス・ユーザー辞書のパス（空なら既定の場所）、変換キーの一覧と
  「キーを押して追加」「削除」、SandS のチェック、sticky shift のキーとヒントのキー（それぞれ
  「キーを押して設定」「消す」。空は `なし`）、選択キー（`asdfjkl`・`1234567890`）、候補の配置（縦・横）、
  結果の1行、「保存」「閉じる」。キーは fcitx5 の書き方で出る（Ctrl-J は `Control+j`、`;` は
  `semicolon`）。
  - 「キーを押して…」のボタンを押してから、設定したいキーを押す。ほかの所をクリックするとやめる（Esc も
    キーとして取るので、Esc ではやめない）。文字に含まれる Shift は名前に入らない（US 配列の Shift+`;` は
    `colon`）。Windows が先に使うキー（Win キーとの組み合わせ・Win キーだけ・Alt+Tab・Alt+Esc・
    Ctrl+Esc・Ctrl+Shift+Esc・Ctrl+Alt+Delete）は受け付けない。
  - 「保存」は、不正な値（変換キーが空など）があれば保存せず、その項目を結果の行に出す。保存できたら
    辞書サーバに読み直しを頼み（つながるのを最大2秒、読み直しを最大10秒待つ）、結果を1行で出す:
    「保存しました。次の打鍵から効きます。」（読み直しで問題があれば、その後にサーバの知らせの1行が続く）、
    「保存しました。辞書サーバが動いていないので、次に起きたときに読みます。」など。
  - 「閉じる」は保存せずに閉じる。
- **設定ファイル**: `%APPDATA%\Sekka\config.json`（PowerShell では `"$env:APPDATA\Sekka\config.json"`）。
  読むのは辞書サーバだけで、TIP は読まない。中身は次で見る:

  ```powershell
  Get-Content "$env:APPDATA\Sekka\config.json"
  ```

- **既定値から始める**: 「M026 の確認の表」を打つ前に設定ファイルを消し、サーバを起こし直す
  （「M026 の SandS の先行確認」で書いた `config.json` も消える）:

  ```powershell
  Remove-Item "$env:APPDATA\Sekka\config.json"
  ```

  ファイルが無ければ `Remove-Item` は「見つかりません」のエラーを出すが、それでよい。サーバの起こし
  直しは、タスク マネージャーの詳細で `sekka-server.exe` を終了させ、メモ帳で1文字打つ（最初の打鍵は英字の
  まま入り、知らせ「Sekka: 辞書サーバにつながりません（英字をそのまま入力しています）」が1回出る。TIP が
  サーバを起こしたら、その1文字を消す）。
- **辞書のパスの確かめに使う2つ目の置き場所**: マスター辞書を `C:\SekkaDict\master-dict.db` に写しておく:

  ```powershell
  New-Item -ItemType Directory -Force "C:\SekkaDict"
  Copy-Item "C:\Program Files\Sekka\master-dict.db" "C:\SekkaDict\master-dict.db"
  ```

### 11. プロトコル版 5 への入れ替え（M027）

M027 でパイプのプロトコルが版 5 になった（サーバに停止の要求を足した）。版 5 のサーバは版 4 以前の TIP を
断り、版 5 の TIP は版 4 以前のサーバと話せない（版が混ざると、打鍵は英字がそのまま入り、入力位置の近くに
知らせが1回出る）。setup.exe は TIP（x64・x86）・サーバ・設定のダイアログ・辞書を同じ run のものとして
まとめて置くので、入れた版の中で版が混ざることはない。

- 手で入れた版（M023〜M026）と、M027 の wave 1 の setup.exe で入れた版（版 4）からは、準備 4 で前の版を
  外してから、準備 5 で版 5 の setup.exe を入れる。版 4 のサーバは `--stop` を知らないので、外さずに入れても
  入れ直しの道の強制終了（`taskkill`）で止まって置き換わるが、手確認は外してから入れる形で行う。
- 版 5 の setup.exe 同士は、外さずに入れ直してよい（準備 5 の「入れ直す」。入れ直しの道が動いているサーバを
  止めてから置き換える）。

## 確認の表
M023 の結果は PR #24 のコメントに記録した（この節の空欄は M023 のときのまま残す）。

各行の合否の欄に `合` か `否` を書き、否のときは何が起きたかを備考に書く。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| SC2-1 | 登録（準備 5）の後、設定 → 時刻と言語 → 言語と地域 → 日本語 → 言語のオプション → キーボード を開く | 日本語のキーボードに Sekka が出ている。出ないときは「キーボードの追加」の一覧に Sekka が出るか（出たら追加して以下を続ける）を備考に書く |  |  |
| SC2-2 | メモ帳を開き `Win+Space` を押す | 入力方式の一覧の日本語の下に Sekka が出て、選べる |  |  |
| SC2-3 | `regsvr32 /u` で削除し、設定のキーボードと `Win+Space` の一覧を見る | Sekka が一覧から消える（確かめたら登録し直して以下を続ける） |  |  |
| E2 | 登録した状態で `regsvr32` をもう一度続けて実行し、一覧を見る。次に `regsvr32 /u` で削除した後、登録していない状態でもう一度 `regsvr32 /u` を実行する | `regsvr32` を2回続けても一覧の Sekka は1つ。登録していない状態の `regsvr32 /u` は失敗のダイアログを出しても、一覧と他の IME（Microsoft IME など）を変えない |  |  |
| N5 | 準備 1 で控えた既定の入力方式とキーボードの一覧を、登録の後と削除の後に見比べる | 登録の前後で既定の入力方式と Microsoft IME が変わらない（Sekka が勝手に既定にならない、他の入力方式が消えたり無効になったりしない） |  |  |
| SC3-1 | メモ帳で Sekka を選び、`kanji` と打って Ctrl-J、続けて Enter | プリエディットに かんじ が出て、Enter で かんじ が確定し、その後に改行が1つ入る |  |  |
| SC3-2 | メモ帳で `Kanji` + Ctrl-J、Enter | プリエディットに 漢字 が出て、Enter で 漢字 が確定し、その後に改行が1つ入る |  |  |
| SC3-3 | メモ帳で `kanJi` + Ctrl-J、Enter | プリエディットに 感じ が出て、Enter で 感じ が確定し、その後に改行が1つ入る |  |  |
| SC3-4 | メモ帳で `KAnji` + Ctrl-J、Enter | プリエディットに 漢字 が出て、Enter で 漢字 が確定し、その後に改行が1つ入る |  |  |
| SC4-1 | Edge のアドレスバーで Sekka を選び、`kanji` + Ctrl-J、Enter | アドレスバーのプリエディットに かんじ が出て、Enter で かんじ が確定し、その後に移動（検索）が起きる |  |  |
| SC4-2 | Edge のアドレスバーで `Kanji` + Ctrl-J、Enter | 漢字 が出て確定し、その後に移動が起きる |  |  |
| SC4-3 | Edge のアドレスバーで `kanJi` + Ctrl-J、Enter | 感じ が出て確定し、その後に移動が起きる |  |  |
| SC4-4 | Edge のアドレスバーで `KAnji` + Ctrl-J、Enter | 漢字 が出て確定し、その後に移動が起きる |  |  |
| SC4-5 | Sekka を切った状態で Edge のアドレスバーに `data:text/html,<textarea autofocus></textarea>` を入れて開く（ネットワークは要らない）。ページの中のテキスト欄で Sekka を選び、`kanji` + Ctrl-J、Enter | テキスト欄のプリエディットに かんじ が出て、Enter で かんじ が確定し、その後に改行が1つ入る |  |  |
| SC4-6 | 同じテキスト欄で `Kanji` + Ctrl-J、Enter | 漢字 が確定し、その後に改行が1つ入る |  |  |
| SC4-7 | 同じテキスト欄で `kanJi` + Ctrl-J、Enter | 感じ が確定し、その後に改行が1つ入る |  |  |
| SC4-8 | 同じテキスト欄で `KAnji` + Ctrl-J、Enter | 漢字 が確定し、その後に改行が1つ入る |  |  |
| SC5-1 | メモ帳で `Kanji` + Ctrl-J（プリエディットがある状態）の後に Tab | プリエディットの 漢字 が確定してから Tab が届く（漢字 の後にタブ文字） |  |  |
| SC5-2 | Edge のページの中のテキスト欄（SC4-5 のページ）で `Kanji` + Ctrl-J の後に Tab | 漢字 が確定してから Tab が届く（フォーカスが次へ移るか、テキスト欄の外へ出る） |  |  |
| SC5-3 | メモ帳で、プリエディットが無いときに Ctrl-S と Alt-F を押す | Sekka を使わないときと同じに届く（Ctrl-S で保存のダイアログ、Alt-F でファイルのメニュー） |  |  |
| SC5-4 | Edge で、プリエディットが無いときに Ctrl-S と Alt-F を押す | Sekka を使わないときと同じに届く（Ctrl-S で保存のダイアログ、Alt-F でメニュー） |  |  |
| E7 | メモ帳で `aiu` に続けて間を置かずに Tab を押す（Tab を `u` に重ねるくらい速く）。Ctrl-J は押さない（押さないので `aiu` はローマ字のまま確定する） | `aiu` が確定してから Tab が入り、順序が入れ替わらない（Tab が aiu より前に入らない） |  |  |
| SC6-1 | タスク マネージャーの詳細で `sekka-server.exe` を終了させ、すぐにメモ帳で `kanji` と打つ | 英字 `kanji` がそのまま入り、メモ帳が固まらない |  |  |
| SC6-2 | SC6-1 の直後の画面を見る | 入力位置の近くに小さな知らせ「Sekka: 辞書サーバにつながりません（英字をそのまま入力しています）」が約5秒出る。フォーカスはメモ帳のまま（打ち続けられる）。同じ知らせは打つたびには出ない |  |  |
| SC6-3 | 続けてメモ帳で数文字打ち（5秒ほど空けてもう一度打ち）、`Kanji` + Ctrl-J | サーバが起こされ（タスク マネージャーに `sekka-server.exe` が戻る）、変換できるようになる（漢字 がプリエディットに出る） |  |  |

## M024 の確認の表

候補ウィンドウ・選び直し・文字種の切り替え・ヒント・表示属性・ガイドの確かめ。期待は、サーバの
統合テスト（`server/tests/candidates.rs`）で確かめた値と fcitx5-sekka の docs/usage.md（選び直しの操作表、
「ヒントによる候補の絞り込み」、ガイドの段落）と同じ。手確認ではフル辞書（SKK-JISYO.L 由来）を使う
ので、候補の並びそのものは辞書による。下の表はフル辞書でも変わらない語と動きだけを期待に書く。

メモ帳の行は準備 6 のとおりメモ帳で、Edge の行は SC4-5 のページ（`data:text/html,<textarea
autofocus></textarea>`）のテキスト欄で確かめる。「メモ帳と Edge」の行は両方で確かめ、どちらかが否なら
否と書き、備考にどちらで何が起きたかを書く。各行は、前の行の確定が終わった空のプリエディットから
始める。

確定（Enter・ラベルのキー・クリック・ヒントでの確定・次の打鍵での確定）はユーザー辞書に学習され、
同じ読みの第1候補が変わる（学習した語が先に並ぶ）。ヒントでの確定も本体の読み（`Kandou;aida` なら
かんどう）で学習する。表を上から順に打つと、前の行の確定が後の行の第1候補を変える。そのため期待は
特定の語でなく「その時の第1候補」「ヒントのキーを押す前の表示」に対して判定する。表や説明に書いた語
（漢字・間道 など）は、空のユーザー辞書（`%APPDATA%\Sekka\user-dict.db` が無い状態）での例である。
生成したかな（Ctrl-U・Ctrl-I・Ctrl-K で作ったひらがな・カタカナ）の確定は学習しないので、その期待は
学習で変わらない。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| M024-SC1-1 | メモ帳で `Kanji` + Ctrl-J + Ctrl-J を打ち、候補ウィンドウを見る。続けて `s`（2つ目のラベルのキー）を押す | プリエディットの近く（下、入らなければ上）に候補ウィンドウが出る。候補は縦に1ページ7件並び、頭に `a. ` `s. ` `d. ` `f. ` `j. ` `k. ` `l. ` のラベルが付き、1ページ目の先頭（その時の第1候補）を選んでいる（色が反転している）。最後の行にページ（`1/2` など）が出る。`s` で2つ目の候補が確定し、改行は入らない。候補ウィンドウは閉じる | 合 |  |
| M024-SC1-2 | メモ帳で `Kanji` + Ctrl-J + Ctrl-J の後、候補ウィンドウの3つ目の候補をマウスでクリックする | クリックした候補が確定し、改行は入らない。候補ウィンドウは閉じる。メモ帳の入力位置にそのまま打ち続けられる | 合 |  |
| M024-SC2-1 | メモ帳と Edge で、`Kou` + Ctrl-J + Ctrl-J（候補ウィンドウが開く）の後に Ctrl-J、Ctrl-N を続けて押し、最後のページで Ctrl-N をもう一度押す | Ctrl-J・Ctrl-N のたびに次のページへ移り、そのページの先頭の候補を選ぶ（プリエディットもその候補になる）。最後のページの次は最初のページに戻る。何も確定しない | 合 |  |
| M024-SC2-2 | メモ帳と Edge で、`Kou` + Ctrl-J + Ctrl-J の後に Ctrl-P、続けてもう一度 Ctrl-P | 最初のページの前は最後のページへ移り、次の Ctrl-P でその前のページへ移る。どちらもそのページの先頭の候補を選ぶ。何も確定しない | 合 |  |
| M024-SC2-3 | メモ帳と Edge で、`Kou` + Ctrl-J + Ctrl-J の後に Ctrl-N、Enter | Ctrl-N で選んだ2ページ目の先頭の候補が確定し、その後に Enter がアプリに届く（メモ帳・Edge のテキスト欄では改行が入る）。候補ウィンドウは閉じる | 合 |  |
| M024-SC2-4 | メモ帳と Edge で、`Kou` + Ctrl-J（第1候補の表示）を見てから Ctrl-J、Ctrl-N、Ctrl-N の後に Esc | 選び直しを始める前の候補（最初の Ctrl-J で出た第1候補）に戻り、候補ウィンドウが閉じる。何も確定しない。プリエディットは変換対象の下線のまま | 合 |  |
| M024-SC2-5 | M024-SC2-4 を Esc の代わりに Ctrl-G で行う | M024-SC2-4 と同じ（選び直しを始める前の候補に戻り、候補ウィンドウが閉じ、何も確定しない） | 合 |  |
| M024-SC2-6 | メモ帳と Edge で、`Kanji` + Ctrl-J + Ctrl-J の後に BackSpace | 候補ウィンドウが閉じ、プリエディットが元のローマ字の最後の1文字を消した `Kanj` になる（入力中の下線）。何も確定しない | 合 |  |
| M024-SC2-7 | メモ帳と Edge で、`Kanji` + Ctrl-J + Ctrl-J の後に Ctrl-L、続けて Ctrl-A | Ctrl-L で `Kanji`（半角英字）の候補に、Ctrl-A で漢字の候補（Ctrl-L の前に選んでいたその時の第1候補）に切り替わる。どちらも候補ウィンドウはその候補を選んだまま開いていて、何も確定しない | 合 |  |
| M024-SC2-8 | メモ帳と Edge で、`Kanji` + Ctrl-J + Ctrl-J の後に、Ctrl-U・Ctrl-I・Ctrl-K・Ctrl-L・Ctrl-E のどれか1つを押す。1つ確かめるたびに Enter で確定し、次のキーは `Kanji` + Ctrl-J + Ctrl-J からやり直す | Ctrl-U → かんじ、Ctrl-I → カンジ、Ctrl-K → カンジ、Ctrl-L → Kanji、Ctrl-E → Ｋａｎｊｉ の候補に切り替わり、候補ウィンドウはその候補を選ぶ。何も確定しない | 合 |  |
| M024-SC2-9 | メモ帳と Edge で、`Kanji` + Ctrl-J（第1候補の表示中、候補ウィンドウは閉じている）の後に Ctrl-K、続けて Enter | Ctrl-K で候補ウィンドウを開かずにプリエディットが カンジ に替わり、Enter で カンジ が確定してから改行が入る | 合 |  |
| M024-SC3-1 | メモ帳と Edge で、`Kandou;aida` + Ctrl-J、続けて Enter | 打っている間のプリエディットは `Kandou;aida` のまま。Ctrl-J で 間道 になり、Enter で 間道 が確定して改行が入る | 合 |  |
| M024-SC3-2 | メモ帳と Edge で、`Kandou` + Ctrl-J（第1候補の表示）の後に `;aida` + Ctrl-J、続けて Enter | `;` で何も確定せずプリエディットが `Kandou;` に戻り（入力中の下線）、`aida` + Ctrl-J で 間道 になる。Enter で 間道 が確定して改行が入る（`Kandou` + Ctrl-J で出た第1候補は確定しない） | 合 |  |
| M024-SC3-3 | メモ帳と Edge で、`Kandou` + Ctrl-J（第1候補の表示）の後に `;ai` を打ち、Esc、続けて Enter | Esc でヒントのキーを押す前の表示（`Kandou` + Ctrl-J で出た第1候補）に戻る（変換対象の下線）。何も確定しない。Enter でその候補が確定して改行が入る | 合 |  |
| M024-SC4-1 | メモ帳と Edge で `Kanji` を打ち（下線を見る）、Ctrl-J を押し（下線を見る）、Ctrl-J でもう一度（下線を見る）、Esc、Enter | 打っている間（入力中）は点線の下線、Ctrl-J の後の第1候補（変換対象）は太い実線の下線で、見た目が違う。選び直し中も太い実線。Enter で確定した候補には下線が残らない | 合 |  |
| M024-SC4-2 | メモ帳と Edge で `Kanji` + Ctrl-J の後に `Nihongo` を打ち、その後は何も押さずに待つ | `N` を打った時点で `Kanji` + Ctrl-J で出た第1候補が確定する。ローマ字を打つたびにプリエディットの近く（候補ウィンドウと同じ場所・同じ見た目の小さな窓）に、いま Ctrl-J を押したら出る第1候補が `[日本語]` の形で出る（`nihongo` なら `[にほんご]`）。最初の Ctrl-J から約30秒たつと、何も押さなくてもガイドが消える。消えたときにプリエディット（Nihongo）も文書の文字も変わらない | 合 |  |
| M024-SC5-1 | Edge のテキスト欄で `Kou` + Ctrl-J + Ctrl-J の後、ラベルのキー（例: `d`）で確定する。同じことを、Ctrl-N・Ctrl-P でページを移ってからラベルのキーで、候補のクリックで、それぞれ行う。最後に続けて `aiu` と打つ | どの選び方の間も、Edge のテキスト欄のフォーカスとカーソル（点滅）が保たれ、候補ウィンドウが前面のウィンドウにならない（Edge のタイトルバーが非活性の色にならない）。最後の `aiu` がそのままテキスト欄に入る | 合 |  |
| M024-E8 | メモ帳で `Kanji` + Ctrl-J の後に `Nihongo` を打ち、ガイドが出ている間に Alt-Tab で別のアプリ（Edge のテキスト欄。何か文字を入れておく）へ切り替え、30秒以上待ってから両方の文字を見る | 切り替えた時点でガイドが消える。30秒たっても、時間が来ても、メモ帳の文字・Edge の文字のどちらも書き換わらない（何も消えない・増えない） | 合 |  |
| M024-E9 | メモ帳で `Kanji` + Ctrl-J の後に `Kou` と打ち、ガイドを見ながら数秒おきに1文字ずつ打ち足す（`Kous` → `Kousi` など）。その後は何も押さずに待つ | 打つたびにガイドが新しい第1候補に置き換わる（重ならない）。打ち足しても時間は延びず、最初の Ctrl-J から約30秒でガイドが消える | 合 |  |
| M024-E14 | わざと違う版の組を置く: 準備 2 で取った `sekka_tip.dll` と、M023 の run の artifact の `sekka-server.exe`（版 1）を置いてメモ帳で `Kanji` + Ctrl-J と打つ。確かめたら、同じ artifact の2つに戻す | 英字 `Kanji` がそのまま入り、Ctrl-J もそのままメモ帳に届く（メモ帳が固まらない）、入力位置の近くに知らせ「Sekka: 辞書サーバにつながりません（英字をそのまま入力しています）」が1回出る。黙って何も起きないことは無い | 合 |  |

## M025 の確認の表

単語登録（Ctrl-R）の表示、登録と学習の共有（メモ帳・Edge・Notepad++ の 32 ビット版・選んだストアアプリ）、
32 ビットのアプリ、ストアアプリ、サーバを起こし直した後とサインインし直した後の永続の確かめ。準備 1〜8
（x64 と x86 の TIP の登録、HKCU の Run への登録、Notepad++ の 32 ビット版と選んだストアアプリ）を
済ませてから、表を上から順に打つ（準備 9 の診断アプリは、この表でなく「M025 の IMM32 の確認の表」で
使う）。各行は、前の行の確定が終わった空のプリエディットから始める。
Edge の行は SC4-5 のページ（`data:text/html,<textarea autofocus></textarea>`）のテキスト欄で、ストアアプリの
行は準備 8 で選んだストアアプリの文字の欄で確かめる。

学習の注: 確定（Enter・ラベルのキー・クリック・次の打鍵での確定）はユーザー辞書に学習され、同じ読みの
第1候補が変わる。登録（Ctrl-R から Enter）した語は、次にその読みを変換したときの第1候補になる。表を
上から順に打つと、前の行の確定・登録が後の行の第1候補を変える（M023・M024 の表を先に打った後でも
変わる）。そのため期待は特定の語でなく「その時の第1候補」「Ctrl-R を押す直前の表示」に対して判定する。
表や説明に書いた語（石・席・漢字 など）は、空のユーザー辞書（`%APPDATA%\Sekka\user-dict.db` が無い
状態）とフル辞書（SKK-JISYO.L 由来、準備 3）での例である。組み立て中の語を作る段の確定も学習されうる。

登録に入る打ち方と前提: 期待は fcitx5-sekka の docs/usage.md の単語登録の節と、サーバの統合テスト
（`server/tests/registration.rs`。テスト用の辞書で `Sekka` + Ctrl-J + Ctrl-R、`Seki` + Ctrl-J、`Ka` +
Ctrl-J、Enter で 石火 を登録する打鍵列など）で確かめた値から書いた。手確認はフル辞書なので、次を前提に
する。

- 「辞書に無い読み」には、SKK-JISYO.L（準備 3 の固定コミット）に見出しが無いことを確かめた読み
  `いしび`（`Ishibi`）・`いしか`（`Ishika`）・`いしいし`（`Ishiishi`）・`ひいし`（`Hiishi`）を使う。辞書に
  無い読みの Ctrl-J の第1候補は、あいまい検索で近い読みの語か、読みのひらがな（例: いしび）になる。
  どちらでも Ctrl-R で登録に入れる（変換中であればよい）。
- 組み立てる語は Sekka 自身の変換で作る。空のユーザー辞書なら `Ishi` + Ctrl-J は 石、`Seki` + Ctrl-J
  は 席、`Hi` + Ctrl-J + Ctrl-J の2つ目（ラベル `s`）は 火 になる（フル辞書の並び）。学習の後は
  その時の第1候補・その時の2つ目になる。
- 表示: 登録中は、アプリの入力位置（composition）に読み（いちばん外側の段の読み、入力中の点線の下線、
  カーソルは末尾）が出る。プリエディットの近くのポップアップ（候補ウィンドウと同じ場所・同じ見た目の
  窓）の1行目に灰色のプロンプト（libsekka のまま。いちばん外側の段は `登録 `、入れ子の段は
  `<その段の読み> 登録 `）、2行目に組み立て中の語と縦棒のカーソルが出る。組み立て中に Ctrl-J を
  もう一度押すと、同じポップアップにプロンプト・語・ラベル付きの候補（libsekka の順のまま）とページの
  行が出る。
- 登録中にサーバに届かなくなったときは、見えている読みが確定する（`SC6-1` と同じく英字がそのまま入り、
  知らせが1回出る）。この表では確かめない。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| M025-E1 | メモ帳で `Kanji` + Ctrl-J（その時の第1候補の表示）を見てから Ctrl-R を押す。ポップアップと composition を見たら Esc | Ctrl-R の直後（語が空）も composition は終わらず、読み かんじ が入力中の下線で残る。ポップアップの1行目に灰色の `登録 `、2行目は空で左端に縦棒のカーソル。何も確定しない。Esc でポップアップが消え、Ctrl-R を押す直前の表示（その時の第1候補、変換対象の下線）に戻る | 合 |  |
| M025-SC1-1 | メモ帳で `Ishibi` + Ctrl-J（その時の第1候補を控える）、Ctrl-R。続けて `Ishi` + Ctrl-J、`Hi` + Ctrl-J + Ctrl-J を打ち、ポップアップの候補から 火（空のユーザー辞書なら2つ目、ラベル `s`）をラベルのキーで選ぶ。Enter。続けて `Ishibi` + Ctrl-J、Enter | Ctrl-R で composition に いしび（入力中の下線）、ポップアップに `登録 ` と空の語（カーソル）が出る。`Ishi` を打つ間は語の行が いし（カーソルは末尾）、Ctrl-J で その時の第1候補（例: 石）になる。`Hi` + Ctrl-J + Ctrl-J でポップアップにプロンプト・語・ラベル付きの候補とページの行が出て、ラベルのキーで選んだ候補が語の末尾に入る（例: 石火）。この間 composition は いしび のまま。Enter で composition が組み立てた語（例: 石火）に替わって確定し、ポップアップが消え、改行は入らない（Enter はアプリに届かない）。次の `Ishibi` + Ctrl-J では、その語がその時の第1候補に出る（Ctrl-R の前に控えた候補ではない）。Enter でその語が確定する | 合 |  |
| M025-SC1-2 | メモ帳で `Kanji` + Ctrl-J（その時の第1候補を控える）、Ctrl-R、`Seki` + Ctrl-J、Esc。続けて Enter | Esc でポップアップが消え、composition が Ctrl-R を押す直前の表示（控えたその時の第1候補、変換対象の下線）に戻る。何も確定・登録されない。Enter でその候補が確定して改行が入る | 合 |  |
| M025-SC1-3 | M025-SC1-2 を Esc の代わりに Ctrl-G で行う | M025-SC1-2 と同じ（Ctrl-R を押す直前の表示に戻り、何も確定・登録されない。Enter でその候補が確定して改行が入る） | 合 |  |
| M025-SC1-4 | メモ帳で `Ishika` + Ctrl-J（その時の第1候補を控える）、Ctrl-R、`Kanji` + Ctrl-J（語の行にその時の第1候補）を打ち、Alt+Tab で別のアプリ（Edge）へ移り、数秒してメモ帳へ戻る。続けて `Ishika` + Ctrl-J | 別のアプリへ移った時点でポップアップが消え、メモ帳には何も確定されない（読み いしか も、組み立てていた語も、Ctrl-R の前の候補も残らない）。戻った後の `Ishika` + Ctrl-J は控えた候補と同じで、組み立てていた語が第1候補にならない（何も登録されていない）。アプリが自分で composition を終えた場合に読みが残るのは許す（備考に書く） | 合 | 1回目（2026-12-10、run 48404473586）: 合 — 「Alt+Tab で Edge へ移ると、メモ帳が自分で composition を終え、Ctrl-R で composition に出ていた読み いしか（平仮名）を確定して残した。戻った後の `Ishika` + Ctrl-J は控えた候補と同じで、登録はされていない。裁定（2026-12-10）『(1)で良いと思う』: 合・備考に記録。登録中の OnKillThreadFocus で読みを消す直しは後の milestone へ」 |
| M025-E2 | メモ帳で `Kanji` + Ctrl-J（その時の第1候補を控える）、Ctrl-R、`Seki` + Ctrl-J、Ctrl-R（入れ子）。続けて `Ishi` + Ctrl-J、Enter、Esc、Enter。次に、もう一度 `Kanji` + Ctrl-J、Ctrl-R、`Seki` + Ctrl-J、Ctrl-R、`Ishi`、Esc、Esc、Enter | 2回目の Ctrl-R で composition は かんじ のまま、ポップアップの1行目が `せき 登録 `、語は空になる。`Ishi` + Ctrl-J で語が その時の第1候補（例: 石）、プロンプトは `せき 登録 ` のまま。Enter で内側の段が終わり（その語を せき に登録、何も確定しない）、1行目が `登録 `、語が内側で登録した語に戻る。Esc で外側の段も取り消され、Ctrl-R を押す直前の表示（控えた候補）に戻り、Enter でそれが確定する（かんじ には何も登録されない）。2回目の手順では、最初の Esc で `せき 登録 ` の段だけが取り消され、1行目が `登録 `、語が `Seki` + Ctrl-J で出た候補に戻る。次の Esc で Ctrl-R を押す直前の表示に戻り、Enter でそれが確定する | 合 |  |
| M025-E3 | メモ帳で `Kanji` + Ctrl-J、Ctrl-R の後に、語が空のまま Enter。続けて Esc、Enter。次に `OkonaU` + Ctrl-J、Ctrl-R、Enter | 語が空の Enter は何もしない（登録のまま、ポップアップと composition の かんじ はそのまま、何も確定せず改行も入らない）。Esc で Ctrl-R の前の表示に戻り、Enter でその候補が確定する。`OkonaU` + Ctrl-J（送り仮名付きの変換、その時の第1候補。空のユーザー辞書なら 行う）の Ctrl-R は何もしない（ポップアップが出ず、表示は変わらず、何も確定しない）。Enter でその候補が確定して改行が入る（fcitx5-sekka の README と同じ） | 合 |  |
| M025-SC2-1 | メモ帳で `Kou` + Ctrl-J + Ctrl-J を打ち、候補ウィンドウの2つ目をラベル `s` で確定する（その語を控える）。1秒以上待ってから Edge のテキスト欄で `Ishibi` + Ctrl-J、Enter、`Kou` + Ctrl-J + Ctrl-J を見て Esc、Enter | Edge の `Ishibi` + Ctrl-J のその時の第1候補が M025-SC1-1 でメモ帳で登録した語。`Kou` の候補ウィンドウの先頭（その時の第1候補）がメモ帳で控えた語で、並びがメモ帳で次に `Kou` + Ctrl-J + Ctrl-J を打ったときと同じ | 合 |  |
| M025-SC2-2 | M025-SC2-1 の Edge の手順を Notepad++ の 32 ビット版で行う | Edge と同じ（登録した語と、学習した語がその時の第1候補に出て、並びがメモ帳と同じ） | 合 |  |
| M025-SC2-3 | M025-SC2-1 の Edge の手順を選んだストアアプリで行う | Edge と同じ | 合 |  |
| M025-SC2-4 | 選んだストアアプリで `Hiishi` + Ctrl-J、Ctrl-R、`Hi` + Ctrl-J、`Ishi` + Ctrl-J、Enter（組み立てた語を控える）。Notepad++ の 32 ビット版で `Ishiishi` + Ctrl-J、Ctrl-R、`Ishi` + Ctrl-J、`Ishi` + Ctrl-J、Enter（組み立てた語を控える）。1秒以上待ってからメモ帳で `Hiishi` + Ctrl-J、Enter、`Ishiishi` + Ctrl-J、Enter | ストアアプリと Notepad++ でそれぞれ控えた語が確定する。メモ帳の `Hiishi` + Ctrl-J のその時の第1候補がストアアプリで登録した語、`Ishiishi` + Ctrl-J のその時の第1候補が Notepad++ で登録した語 | 合 |  |
| M025-SC3-1 | Notepad++ の 32 ビット版の新しいタブで、`kanji` + Ctrl-J、Enter、`Kanji` + Ctrl-J、Enter、`kanJi` + Ctrl-J、Enter、`KAnji` + Ctrl-J、Enter（「確認の表」の SC3-1〜SC3-4 と同じ打鍵） | メモ帳と同じ結果: `kanji` は かんじ、`Kanji`・`KAnji` は その時の第1候補（空のユーザー辞書なら 漢字）、`kanJi` は その時の第1候補（空のユーザー辞書なら 感じ）がプリエディットに出て、Enter でそれが確定し、その後に改行が1つ入る | 合 | 1回目（2026-12-10、run 48404473586）: 否 — 「Enter で候補は確定するが、改行が入らない（Notepad++ 32 ビット版）。M025-SC3-3 の Tab は確定の後に届いた」。INTENT C3 で M025 の中で直すと裁定。2回目（2026-12-11、run 48564363146、案A）: 否 — 「Enter を押すと変換後の文字が下へずれるように見える」（改行が確定した語の前に入った）。3回目（2026-12-11、run 48785436791、案B）: 合 — 入力補完を切った状態。1回目は否（改行が入らない）、2回目（案A）は否（改行が語の前に入る） |
| M025-SC3-2 | M025-SC3-1 と同じ打鍵を選んだストアアプリで行う（1行の欄なら改行の代わりに、そのアプリの Enter の働きが起きる） | メモ帳と同じ候補がプリエディットに出て、Enter でそれが確定し、その後に Enter がアプリに届く | 合 |  |
| M025-SC3-3 | Notepad++ の 32 ビット版で `Kanji` + Ctrl-J（プリエディットがある状態）の後に Tab。続けて、プリエディットが無いときに Ctrl-S と Alt-F を押す | Tab: プリエディットのその時の第1候補が確定してから Tab が届く（候補の後にタブ文字）。Ctrl-S・Alt-F: Sekka を使わないときと同じに届く（Ctrl-S で保存のダイアログ、Alt-F でファイルのメニュー） | 合 | 1回目（2026-12-10、run 48404473586）: 合。2回目: 報告なし。3回目（2026-12-11、run 48785436791、案B）: 合 — 入力補完を切った状態 |
| M025-E9 | タスク マネージャーの詳細で `sekka-server.exe` を終了させる（サインインし直さない）。すぐに Notepad++ の 32 ビット版で `kanji` と打ち、5秒ほど空けて数文字打ち、`Kanji` + Ctrl-J、Enter | 最初の打鍵は英字 `kanji` がそのまま入り、Notepad++ が固まらず、入力位置の近くに知らせ「Sekka: 辞書サーバにつながりません（英字をそのまま入力しています）」が1回出る。x86 の TIP が 64 ビットのサーバを起こし、タスク マネージャーの詳細に `sekka-server.exe` が戻る（プラットフォームの列が 64 ビット）。続く `Kanji` + Ctrl-J でその時の第1候補に変換でき、Enter で確定する | 合 |  |
| M025-SC4-1 | ここまでの登録と学習の後、最後の確定から1秒以上待ってから、タスク マネージャーの詳細で `sekka-server.exe` を終了させる。メモ帳で数文字打ってサーバを起こし（最初の打鍵は英字のまま入り知らせが出る）、5秒ほど空けて `Ishibi` + Ctrl-J、Enter、`Kou` + Ctrl-J + Ctrl-J を見て Esc、Enter | サーバが起き直り、`Ishibi` + Ctrl-J のその時の第1候補が M025-SC1-1 で登録した語、`Kou` の候補ウィンドウの先頭が M025-SC2-1 で学習した語で、並びが止める前と同じ（登録と学習が残っている） | 合 |  |
| M025-SC4-2 | サインアウトしてサインインし直す。ほかのアプリで何も打たずに、タスク マネージャーの詳細に `sekka-server.exe` が出た（HKCU の Run でサーバが起きた）のを見てから、最初に選んだストアアプリを開いて `Kanji` + Ctrl-J、Enter | 最初の打鍵から変換できる（Run で起きたサーバにつながる。英字がそのまま入らず、知らせも出ない）。その時の第1候補が確定する。サインインの直後の Run の起動の遅延の間（`sekka-server.exe` が出る前）に打った打鍵は、英字のまま入り知らせが1回出る（黙って失敗しない。遅延の間に打ってしまったときは備考に書く） | 合 | 1回目（2026-12-10、run 48404473586）: 否 — 「サインインの直後は Run の起こし方の遅延でサーバが未起動で、最初の打鍵で『辞書サーバにつながりません』の知らせが出た（その後すぐ変換できた）。`sekka-server.exe` が起きるまで待てば知らせは出ず、最初の打鍵から変換できた。裁定（2026-12-10）『(1) 遅延を受け入れ SC4・E11 の書き方を直す』」（INTENT C2 で期待を直した）。2回目: 報告なし。3回目（2026-12-11、run 48785436791、案B）: 合 — 1回目は否（遅延の間に打って知らせが出た。INTENT C2 で書き方を直した） |
| M025-SC4-3 | M025-SC4-2 の後、メモ帳で `Ishibi` + Ctrl-J、Enter、`Hiishi` + Ctrl-J、Enter、`Ishiishi` + Ctrl-J、Enter、`Kou` + Ctrl-J + Ctrl-J を見て Esc、Enter | サインインし直す前に登録した語（M025-SC1-1・M025-SC2-4）がそれぞれの読みのその時の第1候補に出て、`Kou` の候補ウィンドウの先頭と並びがサインインし直す前と同じ | 合 |  |
| M025-SC5-1 | 準備 8 の選び方で選んだストアアプリについて、Process Explorer の `Integrity Level` 列を見て、そのアプリで `Kanji` + Ctrl-J、Enter と打ち、Sekka で変換できることを確かめる | 選んだストアアプリの名前と、`Integrity Level` 列が `AppContainer` であること、そのアプリで変換できた（その時の第1候補が確定した）こと（サーバのパイプは AppContainer に AC だけを許すので、変換できれば LPAC でない）を記録欄に書いてある | 合 | 1回目（2026-12-10、run 48404473586）: 合 — 「付箋（`Microsoft.Notes.exe`）。Integrity 列は AppContainer。…。サーバのパイプは AC だけを許すので、付箋で変換できたことから LPAC でない」（中略は、手順書の旧い見分け方〔プロパティのグループの一覧〕が誤りだったという指摘で、INTENT C4 で見分け方を直した。全文は PR #28 の1回目の記録）。2回目: 報告なし。3回目（2026-12-11、run 48785436791、案B）: 合 — Process Explorer の列の名前は `Integrity Level`（View → Select Columns → Process Image）。付箋（Microsoft.Notes.exe）は AppContainer で、変換できた |
| M025-SC5-2 | Notepad++ を起動した状態で、タスク マネージャーの詳細のプラットフォーム（またはアーキテクチャ）の列を見る | Notepad++ の版（8.9.9.1 の 32-bit x86 版）と、`notepad++.exe` が 32 ビットと出ることを記録欄に書いてある | 合 |  |

注:

- `M025-SC1-4`: TIP が composition を終えたときは、TIP が composition の読みを消してから終えるので、
  何も残らない。アプリが自分で composition を終えた場合（フォーカスの移り方による）は、読みが文書に
  残ることがある。そのときも登録はされない。
- `M025-SC4-1`・`M025-SC4-3`: 学習と登録は、確定のたびに sled の背景の書き出し（約 500ms）で
  `user-dict.db` に書かれる。サーバを止める直前（約 500ms）の学習と登録は失われうる（受け入れた
  制約）。そのため確定から1秒以上待ってから止める。
- `M025-E9`: HKCU の Run は、サインインのときにだけ働く。この行はサインインし直さずに、x86 の TIP が
  サーバを起こすことを確かめる。ストアアプリの TIP はサーバを起こさないので、ストアアプリで最初に打つ
  確かめはサインインし直した直後（`M025-SC4-2`）だけで行う。
- `M025-SC4-2`: サインインの直後は Windows が Run の起動を遅らせることがある（準備 7）。この行は
  サーバが起きたのを見てから打つ。遅延の無い起こし方は M027 のインストーラで決める。

## M025 の IMM32 の確認の表

1回目の手確認で `M025-SC3-1` が否だった（Notepad++ の 32 ビット版で、Enter で確定はするが改行が入らない。
`M025-SC3-3` の Tab は届いた）。直しは2回あった。

- 1回目の直し（案A）: TIP は CUAS の文脈でだけ、libsekka が「確定してから素通し」と判定したキー
  （プリエディットがあるときの Enter・Tab など）を Test 段で確定して、キーをアプリへ素通しした。2回目の
  手確認（2026-12-11、CI の run 48564363146 の artifact）で `M025-IMM-1`・`M025-SC3-1` が否だった:
  Notepad++ で改行が確定した語の**前**に入り、診断アプリでは元のキー（`WM_KEYDOWN vk=0x09 VK_TAB`）が
  確定の結果（`WM_IME_COMPOSITION … GCS_RESULTSTR`・`WM_IME_CHAR`・`WM_IME_ENDCOMPOSITION`）より先に出た。
- 今の直し（案B）: TIP は CUAS の文脈でだけ、確定してから素通しするキーを Test 段・本番段とも食べ、
  本番段で確定を書いた後、元のキー（押下の `WM_KEYDOWN` と、離したときの `WM_KEYUP`）を同じスレッドの
  フォーカスのある窓へ post で返す。Test 段で食べるので押下は `VK_PROCESSKEY` に置き換わり、返したキーは
  確定の結果の後に届く。メモ帳・Edge・ストアアプリなどの普通の TSF の文脈では何も変わらない（キーを
  食べず、返しもしない）。

この表は、案B の直しの入った同じ CI の run の artifact から、x64 と x86 の TIP・サーバ・診断アプリ
（`sekka-imm-probe.exe`、準備 9）を取り、準備 2・4 のとおり入れ替えてから打つ（入れ替えの前にサーバを
終了させ、TIP を読み込んでいるアプリを閉じる。登録はそのままでよい）。Notepad++ の行は、Notepad++ の
32 ビット版の新しい空のタブで、行の頭から打つ（準備 8 で入力補完を切ってある）。期待は「その時の第1候補」
に対して判定する（「M025 の確認の表」の学習の注）。

再確認の範囲（3回目、案B の直しの後）: 打ち直すのは、この表の7行と、「M025 の確認の表」の `M025-SC3-1`・
`M025-SC3-3`（直しが効く行）・`M025-SC4-2`・`M025-SC5-1`（2回目に報告が無かった、期待を直した行）の4行。
「M025 の確認の表」のほかの行は1回目の記録のまま。再確認した行の1回目・2回目の否は備考に残す。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| M025-IMM-1 | Notepad++ の 32 ビット版で `kanji` + Ctrl-J、Enter、`Kanji` + Ctrl-J、Enter | それぞれ確定した語（かんじ、その時の第1候補）の後に改行が1つ入り、次の語は次の行の頭に入る（改行が語の前に入らない、改行が抜けない・二重にならない） | 合 | 2回目（2026-12-11、run 48564363146、案A）: 否 — 「Enter を押すと変換後の文字が下へずれるように見える」（Notepad++ の 32 ビット版で、Enter の改行が確定した語の前に入った）。3回目（2026-12-11、run 48785436791、案B）: 合 — 入力補完を切った状態。2回目（案A）は否（改行が語の前に入った） |
| M025-IMM-2 | Notepad++ の 32 ビット版で `Kanji` + Ctrl-J、Tab | その時の第1候補の後にタブ文字が1つだけ入る（タブ文字が語の前に入らない、抜けない・二重にならない） | 合 | 2回目: 報告なし。3回目（2026-12-11、run 48785436791、案B）: 合 — 入力補完を切った状態で、語の後にタブが1つ入った。入力補完が有効なときは、語が先に入って補完の一覧が出るので、その Tab は補完の選択に使われタブ文字は入らない（英字を直接打ったときと同じ Notepad++ の動き。診断アプリでは語の後に Tab が1つ届くことを M025-IMM-4 で確かめた）。作者の判断で合とし、手順書の Notepad++ の準備に「入力補完を切る」を足す。利用者の裁定（2026-12-11）「(1) IMM-2 は合、手順書に入力補完を切るを足す」 |
| M025-IMM-3 | 診断アプリ（x86、`Sekka IMM probe (x86)`）の窓で Sekka を選び、`Kanji` + Ctrl-J、Enter | `text:` の行が、その時の第1候補の後に `<CR>` が1つ。Enter の押下では、まず `WM_KEYDOWN vk=0xE5 VK_PROCESSKEY` が出て、続いて確定の結果（`WM_IME_COMPOSITION … GCS_RESULTSTR`、その語の `WM_IME_CHAR`、`WM_IME_ENDCOMPOSITION`）が出て、その後に返したキーの `WM_KEYDOWN vk=0x0D VK_RETURN scan=0x1C` がちょうど1つ出る。`WM_CHAR ch=U+000D` はその語の `WM_CHAR` の後に1つ。最後に `WM_KEYUP vk=0x0D VK_RETURN scan=0x1C up` がちょうど1つ（返した `WM_KEYDOWN` の後）出る。その前に離したときの `WM_KEYUP vk=0xE5 VK_PROCESSKEY … up` が出てもよい。備考に Enter の押下から後のメッセージの行をそのまま書き写す | 合 | 2回目: 報告なし。3回目（2026-12-11、run 48785436791、案B）: 合 — `text:` の行は `漢字<CR>…`（画面写しの1行目） |
| M025-IMM-4 | 診断アプリ（x86）で `Kanji` + Ctrl-J、Tab | `text:` の行が、その時の第1候補の後に `<TAB>` が1つ。Tab の押下では、まず `WM_KEYDOWN vk=0xE5 VK_PROCESSKEY` が出て、続いて確定の結果（`WM_IME_COMPOSITION … GCS_RESULTSTR`、その語の `WM_IME_CHAR`、`WM_IME_ENDCOMPOSITION`）が出て、その後に返したキーの `WM_KEYDOWN vk=0x09 VK_TAB scan=0x0F` がちょうど1つ出る。`WM_CHAR ch=U+0009` はその語の `WM_CHAR` の後に1つ。最後に `WM_KEYUP vk=0x09 VK_TAB scan=0x0F up` がちょうど1つ（返した `WM_KEYDOWN` の後）出る。その前に離したときの `WM_KEYUP vk=0xE5 VK_PROCESSKEY … up` が出てもよい。備考に Tab の押下から後の行をそのまま書き写す | 合 | 2回目（2026-12-11、run 48564363146、案A）: 合否の報告なし。診断アプリの `Kanji` + Ctrl-J、Tab の記録（作者の画面写しから書き写したもの）: `106 WM_KEYDOWN vk=0x09 VK_TAB scan=0x0F` / `107 WM_IME_COMPOSITION lparam=0x1C00 GCS_RESULTREADCLAUSE\|GCS_RESULTSTR\|GCS_RESULTCLAUSE` / `108 WM_IME_CHAR ch=U+6F22 漢` / `109 WM_IME_CHAR ch=U+5B57 字` / `110 WM_IME_ENDCOMPOSITION wparam=0x0 lparam=0x0` / `111 WM_IME_NOTIFY wparam=0xF lparam=0x1404F7` / `112 WM_IME_NOTIFY wparam=0x10E lparam=0x0` / `113 WM_CHAR ch=U+0009` / `114 WM_CHAR ch=U+6F22 漢` / `115 WM_CHAR ch=U+5B57 字` / `116 WM_KEYUP vk=0x09 VK_TAB scan=0x0F up`。3回目（2026-12-11、run 48785436791、案B）: 合 — Tab の押下から後の行: `487 WM_KEYDOWN vk=0xE5 VK_PROCESSKEY scan=0x0F` / `488 WM_IME_COMPOSITION lparam=0x1C00 GCS_RESULTREADCLAUSE\|GCS_RESULTSTR\|GCS_RESULTCLAUSE` / `489 WM_IME_CHAR ch=U+6F22 漢` / `490 WM_IME_CHAR ch=U+5B57 字` / `491 WM_IME_ENDCOMPOSITION wparam=0x0 lparam=0x0` / `492 WM_IME_NOTIFY wparam=0xF lparam=0x1506AD` / `493 WM_IME_NOTIFY wparam=0x10E lparam=0x0` / `494 WM_CHAR ch=U+6F22 漢` / `495 WM_CHAR ch=U+5B57 字` / `496 WM_KEYDOWN vk=0x09 VK_TAB scan=0x0F` / `497 WM_CHAR ch=U+0009` / `498 WM_KEYUP vk=0xE5 VK_PROCESSKEY scan=0x0F up` / `499 WM_KEYUP vk=0x09 VK_TAB scan=0x0F up` |
| M025-IMM-5 | メモ帳で `Kanji` + Ctrl-J、Enter と `Kanji` + Ctrl-J、Tab | 直しの前と同じ（その時の第1候補が確定し、その後に改行が1つ、タブ文字が1つ入る） | 合 | 2回目: 報告なし。3回目（2026-12-11、run 48785436791、案B）: 合 |
| M025-IMM-6 | Edge（SC4-5 のページのテキスト欄）で M025-IMM-5 と同じ打鍵 | M025-IMM-5 と同じ | 合 | 2回目: 報告なし。3回目（2026-12-11、run 48785436791、案B）: 合 |
| M025-IMM-7 | 選んだストアアプリ（付箋）で M025-IMM-5 と同じ打鍵 | M025-IMM-5 と同じ（1行の欄なら、改行の代わりにそのアプリの Enter の働きが起きる） | 合 | 2回目: 報告なし。3回目（2026-12-11、run 48785436791、案B）: 合 |

注:

- 次のどれかに当たるときは否とし、診断アプリの窓の行（`text:` の行と、押下から後のメッセージの行）を
  備考にそのまま書き写す: 改行・タブが語の前に入る・抜ける・二重になる。返したキー（`WM_KEYDOWN vk=0x0D`・
  `WM_KEYDOWN vk=0x09`）が確定の結果より先に出る・2つ出る・出ない。返したキーの `WM_KEYUP`
  （`WM_KEYUP vk=0x0D`・`WM_KEYUP vk=0x09`）が無い・2つ出る・返した `WM_KEYDOWN` より先に出る。
- 押下に `WM_KEYDOWN vk=0xE5 VK_PROCESSKEY` が出るのは案B の期待どおりで、否としない（案A の期待とは
  違う）。
- 診断アプリの行の並びは、窓が受けた順のまま。並びも見る。
- 続けて速く打ったとき、Enter を押し続けたとき、Ctrl+Enter など修飾つきのキーで気づいたことがあれば、
  記録の「気づいたこと」に書く。

## M026 の SandS の先行確認

M026 の最初に、SandS の Space の単独タップを文字の確定で出す方式（サーバは、libsekka が離しの時点で
「Space を届けて」と返すキーを、必ずその文字の確定に替える）が、メモ帳と Edge で Linux（fcitx5-sekka）と
同じ結果になるかを確かめる。確かめるのは、Space だけを押して離すと空白が1つ入るか（押しっぱなしの
リピートでも1つ）、Space を押している間の英字が大文字になるか、Space を押している間の英字以外のキーと
プリエディットがあるときのタップが Linux と同じか、の3つ。期待は fcitx5-sekka の docs/usage.md の「SandS と
sticky shift」の節と、サーバの統合テスト（`server/tests/settings.rs` の `e6_sands`）で確かめた打鍵列から
書いた。どれかの行が否なら、残りの行を打った後に作者がそこで止めて相談する（キーの送り返しの決定を
作り直すことになる）。

設定のダイアログはまだ無い（M026 の後の wave で足す）。この確かめでは `config.json` を手で書いて SandS を
on にし、サーバを起こし直して読ませる（サーバは起動のときに設定ファイルを読む）。

準備:

- バイナリ: M026 の wave 1 の Windows の CI の run の artifact `windows-sekka-x64`（`sekka_tip.dll`・
  `sekka-server.exe`）と `windows-sekka-x86`（`sekka_tip.dll`）を、準備 2〜5 のとおり3つとも同じ run から
  取って入れ替える（入れ替えの前にサーバを終了させ、TIP を読み込んでいるアプリを閉じる。登録はそのまま
  でよい）。パイプのプロトコルは版 3 のまま（M025 と同じ）。
- 設定ファイルを書く。一般ユーザーの PowerShell（管理者として実行しない。UAC が切れている WinBoat の
  仮想環境では PowerShell が管理者として開くが、それでよい。`$env:APPDATA` は同じ利用者のものを指す。
  準備 10 の PowerShell の権限）で次を打つ（`%APPDATA%` と
  `\"` はコマンドプロンプトの書き方で、PowerShell ではそのまま打てないので、`$env:APPDATA` と単引用符を
  使う）:

  ```powershell
  New-Item -ItemType Directory -Force "$env:APPDATA\Sekka"
  Set-Content -Encoding utf8 -Path "$env:APPDATA\Sekka\config.json" -Value '{"SandS": true}'
  Get-Content "$env:APPDATA\Sekka\config.json"
  ```

  最後の行の出力が `{"SandS": true}` であればよい。Windows PowerShell 5.1 の `-Encoding utf8` は先頭に
  BOM を付けるが、サーバは BOM 付きのファイルも読む。書いていない項目（変換キー・ヒントのキー・選択キー
  など）は既定値のまま（変換キーは Ctrl-J）。
- サーバを起こし直す: タスク マネージャーの詳細で `sekka-server.exe` を終了させ、メモ帳で1文字打つ。
  最初の打鍵は英字のまま入り、入力位置の近くに知らせ「Sekka: 辞書サーバにつながりません（英字をそのまま
  入力しています）」が1回出る（M023 のまま）。TIP がサーバを起こし、`sekka-server.exe` が詳細に戻ったら、
  その1文字を消してから表を打つ。HKCU の Run（準備 7）でサーバが起きる環境なら、サインアウトして
  サインインし直してもよい。
- 確かめ終わったら設定を戻す: `Remove-Item "$env:APPDATA\Sekka\config.json"`（または
  `Set-Content -Encoding utf8 -Path "$env:APPDATA\Sekka\config.json" -Value '{"SandS": false}'`）の後、
  同じようにサーバを起こし直す。

メモ帳の行は準備 6 のとおりメモ帳で、Edge の行は SC4-5 のページ（`data:text/html,<textarea
autofocus></textarea>`）のテキスト欄で確かめる。各行は、前の行の確定が終わった空のプリエディットから
始める（`M026-W1-7` はその行の手順でプリエディットを置く）。

学習の注: 確定はユーザー辞書に学習され、同じ読みの第1候補が変わる（M023〜M025 の表を先に打った後でも
変わる）。そのため変換の期待は特定の語でなく「その時の第1候補」に対して判定する。表や説明に書いた語
（漢字 など）は、空のユーザー辞書（`%APPDATA%\Sekka\user-dict.db` が無い状態）とフル辞書（SKK-JISYO.L
由来、準備 3）での例である。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| M026-W1-1 | メモ帳で Space を押したまま `k` を押して離し、Space を離す。続けて `anji` + Ctrl-J、Enter | Space を離した時点でプリエディットが `K` で、空白は入らない。`anji` の後はプリエディットが `Kanji`（Shift を押して `K` を打ったときと同じ）、Ctrl-J でその時の第1候補（漢字の語、空のユーザー辞書なら 漢字）になり、Enter で確定する（README の SandS の節の「スペースを押す → `k` → スペースを離す → `anji` + Ctrl-J」と同じ） | 合 |  |
| M026-W1-2 | メモ帳でプリエディットが無い状態で Space だけを押して離す | 空白が1つ入る（Space を押した時点では何も入らず、離した時点で入る）。知らせは出ない | 合 |  |
| M026-W1-3 | メモ帳でプリエディットが無い状態で Space を押しっぱなしにし、リピートが出るほど（1秒ほど）待ってから離す | 空白が1つだけ入る（リピートで増えない） | 合 |  |
| M026-W1-4 | Edge のテキスト欄（`data:text/html,<textarea autofocus></textarea>`）で `M026-W1-1` と同じ打鍵 | `M026-W1-1` と同じ（プリエディットが `K`・`Kanji` の形で、Ctrl-J でその時の第1候補になり、Enter で確定する） | 合 |  |
| M026-W1-5 | Edge のテキスト欄で `M026-W1-2` と同じ打鍵、続けて `M026-W1-3` と同じ打鍵 | どちらも空白が1つだけ入る（合わせて2つ）。ページがスクロールしない・テキスト欄の外へフォーカスが移らない | 合 |  |
| M026-W1-6 | メモ帳でプリエディットが無い状態で、Space を押したまま Enter を押して離し、Space を離す。同じことを Enter の代わりに `1` で行う | Linux と同じ（`e6_sands` で確かめた打鍵列）: Enter・`1` は Shift なしでいつもどおり働き（Space を押さずに Enter・`1` を打ったときと同じ。Enter なら改行が1つ入る）、Space を離しても空白は入らない | 合 |  |
| M026-W1-7 | メモ帳で `kanji` と打ってプリエディットに置いたまま、Space だけを押して離す | Linux と同じ（`e6_sands` で確かめた打鍵列）: Space を押した時点では何も起きず、離した時点でプリエディットが確定し、その後に空白が1つだけ入る（空白が確定した文字の前に入らない、2つ入らない）。プリエディットは空になる | 合 |  |

注:

- 否のときは、何が入ったか（空白の数と位置、プリエディットの形、知らせが出たか）を備考に書く。
- メモ帳と Edge で結果が違うときは、両方の行に何が起きたかを書く。

## M026 の確認の表

設定のダイアログ（`sekka-settings.exe`）で8項目を変えて保存すると次の打鍵から効くこと、設定ファイルの
既定値と不正な値の知らせ、SandS と sticky shift、数字の選択キーと横並びの候補ウィンドウ、プロトコル版 4 の
入れ替えの順を確かめる。準備 1〜11 を済ませ（準備 11 の順で4つのファイルを同じ run から入れ替え、準備 10 の
「既定値から始める」で `config.json` を消してサーバを起こし直してから）、表を上から順に打つ。期待は
fcitx5-sekka の docs/usage.md（SandS と sticky shift・ヒント・候補ウィンドウの節）と、サーバの統合テスト
（`server/tests/settings.rs`・`server/tests/reload.rs` の打鍵列）で確かめた結果から書いた。

- 各行は、前の行の確定が終わった空のプリエディットから始める（`M026-E3` はその行の手順でプリエディットを
  置く）。
- 設定は行ごとにダイアログで変えて「保存」する。保存した設定は次の行に残る（表を上から打つと、各行の
  始めの設定は前の行までに保存したもの）。メモ帳・Edge は開いたままでよく、開き直さない。
- メモ帳の行は準備 6 のとおりメモ帳で、Edge の行は SC4-5 のページ（`data:text/html,<textarea
  autofocus></textarea>`）のテキスト欄で、Notepad++ の行は準備 8 の Notepad++ の 32 ビット版の新しい
  タブで確かめる。

学習の注: 確定（Enter・ラベルのキー・クリック・次の打鍵での確定）はユーザー辞書に学習され、同じ読みの
第1候補が変わる（M023〜M025 の表と先行確認を先に打った後でも変わる）。そのため変換の期待は特定の語で
なく「その時の第1候補」に対して判定する。表や説明に書いた語（漢字・間道 など）は、空のユーザー辞書
（`%APPDATA%\Sekka\user-dict.db` が無い状態）とフル辞書（SKK-JISYO.L 由来、準備 3）での例である。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| M026-SC5-1 | 準備 10 の「既定値から始める」の後（`config.json` が無い状態）、`sekka-settings.exe` を起こして各項目を見て、「閉じる」で閉じる。続けてメモ帳で `Kanji` + Ctrl-J、Enter | ダイアログに fcitx5-sekka と同じ既定値が出る: 辞書のパスとユーザー辞書のパスが空、変換キーが `Control+j` の1つ、SandS のチェックが外れている、sticky shift のキーが `なし`、ヒントのキーが `semicolon`、選択キーが `asdfjkl`、候補の配置が 縦。結果の行は空。「閉じる」では `config.json` は作られない。メモ帳の `Kanji` + Ctrl-J でその時の第1候補（空のユーザー辞書なら 漢字）になり、Enter で確定して改行が入る | 合 |  |
| M026-SC5-2 | ダイアログを起こし、何も変えずに「保存」。PowerShell で `Get-Content "$env:APPDATA\Sekka\config.json"`。メモ帳で `Kanji` + Ctrl-J、Enter | 結果の行に「保存しました。次の打鍵から効きます。」。`%APPDATA%\Sekka\config.json` ができ、`Get-Content` の出力に8つの名前（`DictionaryPath`・`UserDictionaryPath`・`TriggerKey`・`SandS`・`StickyShiftKey`・`HintKey`・`SelectionKeys`・`CandidateLayout`）と既定値（`"Control+j"`・`false`・`"semicolon"`・`"asdfjkl"`・`"Vertical"` など）が見える。メモ帳の変換は変わらない（その時の第1候補、Enter で確定） | 合 |  |
| M026-SC1-1 | メモ帳を開いたまま、ダイアログで変換キーの一覧の `Control+j` を選んで「削除」、「キーを押して追加」を押して Ctrl+O を押し（一覧が `Control+o` だけになる）、「保存」。メモ帳に戻り（開き直さない）、`Kanji` + Ctrl-O、Enter。続けて `Kanji` + Ctrl-J を打って何が起きたかを見て、Enter（残ったものは消してから次の行へ） | 保存の結果の行は「保存しました。次の打鍵から効きます。」。メモ帳の `Kanji` + Ctrl-O でその時の第1候補（変換対象の太い下線）になり、メモ帳の「開く」のダイアログは出ない。Enter で確定する。`Kanji` + Ctrl-J では変換されない（プリエディットが漢字の候補・変換対象の下線にならない。Ctrl-J のその後の扱いは libsekka のまま）。Ctrl-J で何が起きたかを備考に書く | 合 | Ctrl-J で起きたこと: 報告なし |
| M026-SC1-2 | ダイアログで「キーを押して追加」を押して Ctrl+J を押し（一覧が `Control+o` と `Control+j` の2つ）、「保存」。メモ帳で `Kanji` + Ctrl-J、Enter、`Kanji` + Ctrl-O、Enter | 保存の結果の行は「保存しました。次の打鍵から効きます。」。Ctrl-J でも Ctrl-O でも、その時の第1候補になり、Enter で確定する（E2） | 合 |  |
| M026-E3 | メモ帳で `Kan` と打ってプリエディットに置いたまま、ダイアログ（起こしていなければ起こす）に移り、何も変えずに「保存」。Alt+Tab（またはタスクバー）でメモ帳に戻り、`ji` + Ctrl-J、Enter | 保存の結果の行は「保存しました。次の打鍵から効きます。」。メモ帳からダイアログへフォーカスを移した時点で、TIP が composition を終えて `Kan` が打ったまま文書に確定する（TIP の作り。fcitx5 のフォーカスアウトと同じ）。メモ帳に戻った後の `ji` は `Kan` に続かず新しいプリエディットになり、Ctrl-J でその時の第1候補になり、Enter で確定する。プリエディットがあるときの読み直しでプリエディットが残ることは手では見られないので、`server/tests/reload.rs` の `e3_`（Windows の CI の run 48906802794 で実のパイプを通して通った）で確かめる | 合 | 作者の観察（2026-12-12）「ではWindowのフォーカスを移動した時点でpreeditが確定するのでjiはpreeditに続かない」。原因は TIP の作り: フォーカスがほかのアプリへ移ると TIP が composition を終える（`windows-sekka/tip/src/tsf/mod.rs` の `ITfKeyEventSink::OnSetFocus(false)`・`ITfThreadMgrEventSink::OnSetFocus` → `finish_composition`。fcitx5 のフォーカスアウトと同じ、M023 から）ので、ダイアログの「保存」を押す前に `Kan` が確定する。裁定（2026-12-12）「(1)」=「推奨どおり、E3 は合・備考に起きたことを書き、期待は T011 で作りに合わせて直す」。期待を T011 で作りに合わせて直した |
| M026-SC1-3 | ダイアログの辞書のパスに `C:\SekkaDict\master-dict.db`（準備 10 で写したもの）を入れて「保存」。メモ帳で `Kanji` + Ctrl-J、Enter。管理者の PowerShell で `Rename-Item "C:\Program Files\Sekka\master-dict.db" master-dict.db.bak`。メモ帳で `Kanji` + Ctrl-J、Enter。確かめたら `Rename-Item "C:\Program Files\Sekka\master-dict.db.bak" master-dict.db` で名前を戻し、ダイアログの辞書のパスを空にして「保存」、メモ帳で `Kanji` + Ctrl-J、Enter | 保存の結果の行は「保存しました。次の打鍵から効きます。」だけ（知らせは続かない）。保存の次の打鍵から変換が続く（その時の第1候補、英字のまま入らず、知らせも出ない）。`Rename-Item` がエラーなしで通る（サーバが元の `master-dict.db` を手放した）。名前を変えた後も変換が続く。空に戻した保存も「保存しました。次の打鍵から効きます。」で、変換が続く | 合 |  |
| M026-SC1-4 | ダイアログの辞書のパスに開けないパス（無いファイル `C:\SekkaDict\nai.db`）を入れて「保存」。メモ帳で `Kanji` + Ctrl-J、Enter、続けてもう一度 `Kanji` + Ctrl-J、Enter。終わったらダイアログの辞書のパスを空にして「保存」し、メモ帳で `Kanji` + Ctrl-J、Enter | 保存の結果の行は「保存しました。次の打鍵から効きます。」の後にサーバの知らせの1行（例:「Sekka: マスター辞書を開けませんでした（C:\SekkaDict\nai.db）。前の辞書のまま変換します。」）。メモ帳の保存の後の最初の打鍵で、入力位置の近くのポップアップに同じ日本語の1行が1回出て、約5秒で消える。変換は前の辞書のまま続く（その時の第1候補、英字のまま入らない）。2回目の `Kanji` + Ctrl-J では知らせは出ない。空に戻した保存の結果の行は「保存しました。次の打鍵から効きます。」だけで、メモ帳でも知らせは出ず、変換が続く | 合 |  |
| M026-SC5-3 | ダイアログで変換キーの一覧のキーを1つずつ選んで「削除」し、一覧を空にして「保存」。PowerShell で `Get-Content "$env:APPDATA\Sekka\config.json"`。ダイアログを「閉じる」で閉じて起こし直し、変換キーの一覧を見る。メモ帳で `Kanji` + Ctrl-J、Enter | 結果の行に「変換キー が正しくないので保存しませんでした。変換キーは1つ以上、16個までです。」が出て、保存されない。`config.json` は前の保存のまま（`TriggerKey` が `Control+o` と `Control+j` の2つ）。起こし直したダイアログの変換キーも2つのまま。メモ帳の `Kanji` + Ctrl-J はその時の第1候補になり、Enter で確定する | 合 |  |
| M026-N7 | ダイアログで「キーを押して追加」を押して Win+J を押し、ダイアログの空いた所をクリックして捕捉をやめる。もう一度「キーを押して追加」を押して Alt+Tab を押す（窓が切り替わったらダイアログに戻る）。変換キーの一覧を見て、「閉じる」 | Win+J: 結果の行に「このキーは Windows が先に使うので設定できません。別のキーを押してください。」が出て、一覧に足されない。または Windows が先にキーを取り（例: スタートメニューが開く）、ダイアログがフォーカスを失って結果の行に「キーの設定をやめました。」が出て、一覧に足されない。Alt+Tab: 一覧に足されない。結果の行は同じ断りの1行か、Windows が窓を切り替えてダイアログがフォーカスを失ったときは「キーの設定をやめました。」（どちらが出たかを備考に書く）。どの場合も一覧は `Control+o` と `Control+j` の2つのままで、保存しないので `config.json` は変わらない | 合 | 作者の観察（2026-12-12）「キーを押して追加ボタンを押し、Win-Jを押したらstartメニューが展開して変換キー追加に入力されない」。結果の行に出た文（Alt+Tab で出た文を含む）: 報告なし。裁定（2026-12-12）「(1) 推奨どおり、一覧に足されず保存もされていなければ合、備考に起きたことと出た文を書き、期待は T011 で直す」。期待を T011 で直した |
| M026-SC5-4 | ダイアログを閉じた状態で、PowerShell で `Set-Content -Encoding utf8 -Path "$env:APPDATA\Sekka\config.json" -Value '{"HintKey": "Ctrl+;", "SelectionKeys": "qwerty"}'`。準備 10 のとおりサーバを起こし直す。メモ帳で `Kanji` + Ctrl-J、Enter、`Kou` + Ctrl-J + Ctrl-J（候補ウィンドウのラベルを見る）、Enter、`Kanji` + Ctrl-J、Enter。ダイアログを起こして結果の行を見て「閉じる」。次に `Set-Content -Encoding utf8 -Path "$env:APPDATA\Sekka\config.json" -Value '{'` で壊れた JSON にし、サーバを起こし直して、メモ帳で `Kanji` + Ctrl-J、Enter を2回。終わったら `Remove-Item "$env:APPDATA\Sekka\config.json"` で消し、サーバを起こし直す | 読めないキーの文字列と範囲外の選択肢: サーバを起こし直した打鍵（英字のまま入り「つながりません」の知らせが1回）の後、TIP がつながり直した打鍵で、入力位置の近くのポップアップに「Sekka: 設定（config.json）の HintKey・SelectionKeys が正しくないので既定値を使っています」が1回出る。その項目は既定値で動く（ヒントのキーは `;`、候補ウィンドウのラベルは `asdfjkl`）。書いていない変換キーは既定の Ctrl-J で変換できる。続く打鍵では知らせを繰り返さない。ダイアログの結果の行は「config.json の ヒントのキー・選択キー が正しくなかったので、既定値で出しています。」。壊れた JSON: つながり直した打鍵でポップアップに「Sekka: 設定（config.json）を読めないので、すべて既定値を使っています」が1回出て、全項目が既定値で動き（Ctrl-J で変換できる）、2回目では出ない。消した後は知らせが出ない | 合 |  |
| M026-SC2-1 | ダイアログを起こし（`config.json` が無いので既定値が出る）、SandS にチェックを入れて「保存」。メモ帳で Space を押したまま `k` を押して離し、Space を離す。続けて `anji` + Ctrl-J、Enter | 保存の結果の行は「保存しました。次の打鍵から効きます。」。Space を離した時点でプリエディットが `K` で、空白は入らない。`anji` の後はプリエディットが `Kanji`（Shift を押して `K` を打ったときと同じ）、Ctrl-J でその時の第1候補になり、Enter で確定する（README の SandS の節と同じ、`M026-W1-1` と同じ） | 合 |  |
| M026-SC2-2 | メモ帳でプリエディットが無い状態で Space だけを押して離す。続けて Space を押しっぱなしにし、リピートが出るほど（1秒ほど）待ってから離す | どちらも空白が1つだけ入る（合わせて2つ。Space を押した時点では何も入らず、離した時点で入る。リピートで増えない）。知らせは出ない | 合 |  |
| M026-SC2-3 | Edge のテキスト欄で `M026-SC2-1`（保存は済んでいるので打鍵だけ）と `M026-SC2-2` と同じ打鍵 | `M026-SC2-1`・`M026-SC2-2` と同じ（`K`・`Kanji` の形で Ctrl-J でその時の第1候補になり Enter で確定、空白はタップごとに1つ）。ページがスクロールしない・テキスト欄の外へフォーカスが移らない | 合 |  |
| M026-E6 | メモ帳でプリエディットが無い状態で、Space を押したまま Enter を押して離し、Space を離す。同じことを Enter の代わりに `1` で行う。続けて `kanji` と打ってプリエディットに置いたまま、Space だけを押して離す | fcitx5-sekka の README の SandS の節と同じ（`server/tests/settings.rs` の `e6_sands` で確かめた打鍵列、`M026-W1-6`・`M026-W1-7` と同じ）: Enter・`1` は Shift なしでいつもどおり働き（Enter なら改行が1つ、`1` なら `1` が入る）、Space を離しても空白は入らない。プリエディットがあるときのタップは、離した時点でプリエディットが確定し、その後に空白が1つだけ入る（空白が確定した文字の前に入らない、2つ入らない） | 合 |  |
| M026-E7 | Notepad++ の 32 ビット版の新しいタブで、`M026-SC2-1`・`M026-SC2-2` と同じ打鍵と、`kanji` を置いたままの Space のタップ（`M026-E6` の最後と同じ） | 記録だけの行（CUAS の文脈。合否は M027 の通しの確認で問う）。合否の欄には「合」「否」でなく結果を書く（空白の数と位置、プリエディットの形、知らせが出たか）。参考: メモ帳と同じなら、`Kanji` の形で変換・確定し、タップごとに空白が1つ、プリエディットがあるときは確定の後に空白が1つ | 記録: 各テストの期待値の通り（参考に書いたメモ帳と同じ結果。作者の報告） |  |
| M026-SC3-1 | ダイアログで sticky shift の「キーを押して設定」を押して `;` を押し（`semicolon` と出る）、「保存」。メモ帳で `;`、`kanji` + Ctrl-J、Enter。続けて `;`、`;`、Enter | 保存の結果の行は「保存しました。次の打鍵から効きます。」。`;` は入らず、続く `k` が大文字になってプリエディットが `Kanji`、Ctrl-J でその時の第1候補になり、Enter で確定する。`;` を2回でプリエディットに `;` が1つ入り、Enter でその `;` が1つ確定する（README の sticky shift の節と同じ） | 合 |  |
| M026-SC3-2 | Edge のテキスト欄で `M026-SC3-1` の打鍵（保存は済んでいるので打鍵だけ） | `M026-SC3-1` と同じ | 合 |  |
| M026-E8 | メモ帳で `ka`、`;`、BackSpace、`k`、Enter。続けて（ヒントのキーは既定の `semicolon` のまま）`Kandou;aida` + Ctrl-J、Enter | `;` の直後の BackSpace は sticky の取り消しだけで、何も消えない（プリエディットは `ka` のまま）。続く `k` は大文字にならずプリエディットが `kak` の形になり、Enter で確定する。`Kandou;aida` はプリエディットが `KandouAida`（`;` が sticky shift として働く）で、Ctrl-J はヒントの絞り込みにならない（sticky がヒントより優先、README）。その時の第1候補は libsekka のまま | 合 |  |
| M026-SC4-1 | ダイアログで選択キーを `1234567890`、候補の配置を 横 にして「保存」。メモ帳で `Kou` + Ctrl-J、Ctrl-J（候補ウィンドウを見る）、`2`。もう一度 `Kou` + Ctrl-J、Ctrl-J で、3つ目の候補をクリック。もう一度 `Kou` + Ctrl-J、Ctrl-J で、候補と候補の間とページの表示をクリックし、Enter | 候補ウィンドウが1行の横並びで、ラベルが `1.`〜`0.` の数字、1ページ10件（その読みの候補が10件未満のページはその数）で、ページの表示が出る。候補の並びは縦のときと同じ（libsekka の順のまま、並べ替え・省きが無い）。`2` で2つ目の候補が確定する。クリックした候補が確定する。候補と候補の間・ページの表示のクリックでは何も確定せず、窓はそのまま。Enter で選ばれている候補が確定する | 合 |  |
| M026-SC4-2 | ダイアログで sticky shift のキーを「消す」（`なし`）にして「保存」。メモ帳で `Kandou;aida` + Ctrl-J（その時の第1候補を控える）、Enter。次にダイアログでヒントのキーを「消す」（`なし`）にして「保存」し、メモ帳で `Kandou;aida` + Ctrl-J、Enter | 1回目（ヒントのキー `semicolon`）: ヒントの絞り込みが効き、その時の第1候補が読み かんどう のうちヒント あいだ に合う語（例: 間道）。2回目: `;` が普通の文字としてプリエディットに入り（`Kandou;aida`）、Ctrl-J は絞り込まない（1回目の絞り込みの語にならない。出るものは libsekka のまま） | 合 |  |
| M026-E16 | 準備 11 の順のとおりに、TIP（x64・x86）・サーバ・ダイアログの4つを同じ run から入れ替える（表を打つ前に済ませたもの）。準備 11 の 3 の結果を見る | 準備 11 の 3（版 3 の TIP と版 4 のサーバ）では、英字 `kanji` がそのまま入り、入力位置の近くに「Sekka: 辞書サーバにつながりません（英字をそのまま入力しています）」が1回出た（続く打鍵では繰り返さない）。4〜6 の後は最初の打鍵から（またはサーバを起こした打鍵の次から）変換できた。入れ替えた順と run の URL を「M026 の記録」に書いてある | 合 |  |

注:

- 否のときは、何が起きたか（ダイアログの結果の行、知らせの文、プリエディットの形、空白の数と位置）を
  備考に書く。
- メモ帳と Edge で結果が違うときは、両方の行に何が起きたかを書く。
- 表を打ち終わったら、`Remove-Item "$env:APPDATA\Sekka\config.json"` で設定を消し、サーバを起こし直して
  既定値に戻してよい（残してもよい）。

## M027 のインストーラの先行確認

M027 の最初に、Inno Setup の setup.exe（`sekka-0.1.0-setup.exe`）で入れた版が、辞書を手で置かず、サーバを
手で起こさずに変換できるかを確かめる。確かめるのは、setup.exe で入れてメモ帳で変換できるか、管理者として
動くインストーラから自分の利用者の入力方式の一覧に Sekka が足されるか（`sekka-server.exe --add-profile` を
インストーラを起こした利用者の権限で動かす）、x86 の TIP が `C:\Program Files (x86)\Sekka` に置かれて
32 ビットのアプリで読み込まれるか、サインインし直してもサーバが起きているか（HKLM の Run）、の4つ。
どれかの行が否なら、残りの行を打った後に作者がそこで止めて相談する（インストーラの決定を作り直すことになる）。

この確かめは、準備 1〜11 の「置く」「登録と削除」「ログオン時の起動（HKCU の Run）」の手の作業の代わりに
setup.exe を使う。準備 3 の辞書は setup.exe に入っているので作らない。

**準備 A: 手で入れた版を外す**

M023〜M026 で手で入れた版（準備 4 で置いたファイル、準備 5 の `regsvr32` の登録、準備 7 の HKCU の Run の
値 `Sekka`、準備 9 の診断アプリ）を外す。`%APPDATA%\Sekka`（ユーザー辞書の `user-dict.db` と設定の
`config.json`）は消さない（setup.exe で入れた版がそのまま使う）。ただし M026 の確認で変換キーを Ctrl-J から
変えたままなら、この確かめの間は `Remove-Item "$env:APPDATA\Sekka\config.json"` で既定値に戻す。

1. TIP を読み込んでいるアプリ（メモ帳・Edge・Notepad++・ストアアプリ・診断アプリ）を閉じ、タスク
   マネージャーの詳細で `sekka-server.exe` を右クリック → タスクの終了。
2. PowerShell を管理者として開く（スタート → `PowerShell` → 管理者として実行。UAC が切れている WinBoat の
   仮想環境では、普通に開いても管理者で、`$env:APPDATA` は自分の利用者のものを指すので、以下は全部この
   1つの PowerShell で打ってよい）。次を順に打つ:

   ```powershell
   Stop-Process -Name sekka-server -ErrorAction SilentlyContinue
   Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka
   regsvr32 /u "C:\Program Files\Sekka\sekka_tip.dll"
   & "$env:SystemRoot\SysWOW64\regsvr32.exe" /u "C:\Program Files (x86)\Sekka\sekka_tip.dll"
   ```

   `regsvr32` は2回とも成功のダイアログが出る（OK で閉じる）。
3. サインアウトしてサインインし直す（`regsvr32 /u` の後も、エクスプローラーなど動いているプロセスが TIP の
   DLL を掴んだままなので、そのままでは消せない）。サインインし直した後、HKCU の Run の値を外したので
   `sekka-server.exe` は起きない。
4. 管理者の PowerShell で、置いたファイルをフォルダごと消し、消えたことを確かめる:

   ```powershell
   Stop-Process -Name sekka-server -ErrorAction SilentlyContinue
   Remove-Item -Recurse -Force "C:\Program Files\Sekka"
   Remove-Item -Recurse -Force "C:\Program Files (x86)\Sekka"
   Test-Path "C:\Program Files\Sekka", "C:\Program Files (x86)\Sekka"
   Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka -ErrorAction SilentlyContinue
   ```

   `Test-Path` の出力が `False` の2行、最後の行は何も出なければよい。`Remove-Item` が「使用中」で失敗したら、
   その DLL を掴んでいるアプリを閉じるか、もう一度サインインし直してから打ち直す。
5. 準備 9 の診断アプリ（`sekka-imm-probe.exe`、置いたフォルダ）は、置いたフォルダごと消す（登録していない
   ので消すだけでよい。残しても確かめには障らない）。
6. 設定 → 時刻と言語 → 言語と地域 → 日本語の「…」→ 言語のオプション → キーボード の一覧と、メモ帳を開いて
   `Win+Space` の一覧に Sekka が無いことを確かめる（`M027-W1-1`）。

**準備 B: setup.exe で入れる**

1. M027 の wave 1 の PR の GitHub Actions の run を開き、`windows-sekka (Rust, Windows)` ジョブが緑である
   ことを確かめる。その run の artifact `windows-sekka-setup` をダウンロードし、展開する。中身は
   `sekka-0.1.0-setup.exe` の1つ。run の URL を控える（記録欄に書く）。
2. PowerShell で印（Mark of the Web）を外す（展開したフォルダに合わせてパスを直す。例はダウンロードの
   フォルダの下に `windows-sekka-setup` として展開したとき）:

   ```powershell
   Unblock-File "$env:USERPROFILE\Downloads\windows-sekka-setup\sekka-0.1.0-setup.exe"
   ```

3. `sekka-0.1.0-setup.exe` をダブルクリックで実行する。未署名なので SmartScreen（「Windows によって PC が
   保護されました」）が出たら、「詳細情報」→「実行」で進む。出た警告（SmartScreen・Defender、出なければ
   「出ない」）は記録欄に書く。作者の環境は UAC が切れているので、管理者の確認（UAC のダイアログ）は出ない
   （UAC が有効な環境では、ここで管理者の確認が出て、許可した後に進む）。
4. 表の `M027-W1-2` から先は、setup.exe の画面に合わせて上から打つ。

学習の注: 確定はユーザー辞書に学習され、同じ読みの第1候補が変わる（`%APPDATA%\Sekka\user-dict.db` は
M023〜M026 の確認のものを残しているので、空のユーザー辞書とは限らない）。そのため変換の期待は特定の語で
なく「その時の第1候補」に対して判定する。表に書いた語（漢字）は、空のユーザー辞書とフル辞書での例である。

フォーカスの注: TIP は、フォーカスが別の窓（インストーラ・スタートメニュー・タスク マネージャー・
PowerShell・設定のダイアログ）に移ると composition を終える（M026 の確認で確かめたふるまい）。別の窓を
触った後は、メモ帳・Notepad++ の本文をクリックし直してから打つ。`Win+Space` などの OS のキーは Sekka より
先に OS が取る。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| M027-W1-1 | 準備 A のとおりに手で入れた版を外す（`regsvr32 /u` を x64 と x86〔`SysWOW64` の `regsvr32.exe`〕の2回、HKCU の Run の `Remove-ItemProperty`、サインインし直し、`C:\Program Files\Sekka` と `C:\Program Files (x86)\Sekka` の削除）。設定のキーボードの一覧とメモ帳の `Win+Space` の一覧を見て、`Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka -ErrorAction SilentlyContinue` を打つ | どちらの一覧にも Sekka が無い。`Get-ItemProperty` は何も出さない（HKCU の Run に `Sekka` が無い）。`Test-Path` は2つとも `False`。`%APPDATA%\Sekka` は残っている | 合 |  |
| M027-W1-2 | 準備 B のとおりに `sekka-0.1.0-setup.exe` を実行し、画面に従って進める（ライセンスの画面で「同意する」を選んで「次へ」、「インストール」） | 最初の方にライセンスの画面が出て、GPL-3.0-or-later の本文（GNU GENERAL PUBLIC LICENSE Version 3 の文）が出る。同意しないと「次へ」が押せない。インストール先のフォルダを選ぶ画面とスタートメニューのフォルダを選ぶ画面は出ない。終わりの画面に「入力方式の一覧に Sekka が出ないときは、サインインし直してください。Sekka は Win+Space で選びます。」の案内が出て、「完了」で閉じる。エラーのダイアログは出ない | 合 |  |
| M027-W1-3 | PowerShell で `Get-ChildItem "C:\Program Files\Sekka", "C:\Program Files (x86)\Sekka"` を打つ | `C:\Program Files\Sekka` に `sekka_tip.dll`・`sekka-server.exe`・`sekka-settings.exe`・`master-dict.db`・`LICENSE`・`DICTIONARY`（と Inno Setup のアンインストーラ `unins000.exe`・`unins000.dat`）があり、`C:\Program Files (x86)\Sekka` に `sekka_tip.dll` がある。`master-dict.db` は数十 MB ある（辞書を手で置いていない） | 合 |  |
| M027-W1-4 | 入れた直後（サインインし直す前）に、タスク マネージャーの詳細で `sekka-server.exe` の行の「ユーザー名」の列を見て、PowerShell で `Get-ItemProperty -Path 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka \| Select-Object -ExpandProperty Sekka` を打つ | `sekka-server.exe` が1つ、自分の利用者名で動いている（setup.exe がその場で起こした。手で起こしていない）。出力が `"C:\Program Files\Sekka\sekka-server.exe"`（二重引用符を含む） | 合 |  |
| M027-W1-5 | 終わりの画面の案内どおりにする（まず一覧を見て、Sekka が出ていなければサインインし直す）。設定のキーボードの一覧とメモ帳の `Win+Space` の一覧を見る | 日本語の下に Sekka が1つだけ出て、`Win+Space` で選べる。既定の入力方式（設定 → 時刻と言語 → 入力 → キーボードの詳細設定 の「既定の入力方式の上書き」）は入れる前と変わらない。サインインし直したかどうかを備考に書く | 合 | サインインし直したか: 未記入（作者の返答は「サインインし直した: はい・いいえ」のまま、どちらか未記入） |
| M027-W1-6 | メモ帳を開き、本文をクリックして `Win+Space` で Sekka を選ぶ。`Kanji` + Ctrl-J、Enter、Enter | Ctrl-J でその時の第1候補（漢字の語、空のユーザー辞書なら 漢字）になり、1つ目の Enter 1 回で第1候補を確定して改行が1つ入る（Enter はアプリへも渡る。README の Enter の仕様）。2つ目の Enter は改行をもう1つ足すだけ。辞書を手で置いていない。「辞書サーバにつながりません」の知らせは出ない | 合 | Enter 1 回で確定と改行が同時に起きた（作者の報告、README の Enter の仕様どおり）。作者の言葉（2026-12-12）「W1-6 は一度目のEnterの時点で確定と改行が同時に行われる。その動きの方が仕様通り」。期待の訂正は作者の指摘による（2026-12-12）（元の期待は「1つ目の Enter で確定し、2つ目の Enter で改行が1つ入る」） |
| M027-W1-7 | Notepad++ の 32 ビット版（準備 8、入力補完を切ったもの）の新しいタブで、本文をクリックして `Win+Space` で Sekka を選び、`M027-W1-6` と同じ打鍵 | メモ帳と同じ（Ctrl-J でその時の第1候補、Enter 1 回で第1候補を確定して改行が1つ入る、次の Enter は改行をもう1つ足すだけ）。x86 の TIP が `C:\Program Files (x86)\Sekka` から読み込まれ、`C:\Program Files\Sekka` のサーバにつながっている（知らせは出ない） | 合 | Enter 1 回で確定と改行が同時に起きた（作者の報告、README の Enter の仕様どおり）。期待の訂正は作者の指摘による（2026-12-12）（元の期待は「Enter で確定、次の Enter で改行が1つ」） |
| M027-W1-8 | スタート → すべてのアプリ → 「Sekka の設定」を開く。何も変えずに「閉じる」で閉じる | 窓のタイトルが「Sekka の設定」の設定のダイアログ（`sekka-settings.exe`）が開き、今の設定（M027-W1-6 の時点の変換キーなど）が出る。管理者の確認は出ない。閉じた後、メモ帳の本文をクリックし直して `Kanji` + Ctrl-J、Enter が `M027-W1-6` と同じに動く | 合 |  |
| M027-W1-9 | サインアウトしてサインインし直す。手でサーバを起こさず、タスク マネージャーの詳細に `sekka-server.exe` が出るのを待ってから、メモ帳を開いて Sekka を選び `Kanji` + Ctrl-J、Enter | `sekka-server.exe` が自分の利用者名で1つ動いている（HKLM の Run で起きた）。最初の打鍵から変換でき、Ctrl-J でその時の第1候補、Enter 1 回で第1候補を確定して改行が1つ入る。知らせは出ない | 合 | 期待の訂正は作者の指摘による（2026-12-12）（元の期待は「Enter で確定する」。`M027-W1-6` と同じ Enter の仕様に合わせた） |

注:

- `M027-W1-9`: サインインの直後は、Windows が Run の起動を遅らせることがある（準備 7 の HKCU の Run と同じ）。
  `sekka-server.exe` が出る前に打った打鍵は英字のまま入り、入力位置の近くに知らせが1回出る（黙って失敗
  しない）。その場合は、出るまで待ったかどうかと、出るまでのおよその時間を備考に書く。待っても1分ほど出ない
  ときは否として備考に書く。
- 否のときは、何が起きたか（画面の文、エラーのダイアログ、知らせの文、プリエディットの形、PowerShell の
  出力）を備考に書く。
- この確かめの後は、setup.exe で入れた版のまま M027 の後の表に進む（手で入れた版には戻さない）。

## M027 の確認の表

M027 の成功基準 SC1〜SC5・SC9・SC10 を、setup.exe で入れた版で確かめる。入れる・削除する・入れ直す
（SC1〜SC3）と、M023〜M026 の表をメモ帳・Edge・Notepad++ の 32 ビット版・ストアアプリで打ち直すこと
（SC4・SC5・SC9・SC10）を1つの表にまとめた。期待は fcitx5-sekka の docs/usage.md と、M023〜M026 の各表の期待
（その表の前書きと注を含む）、準備 5 の setup.exe の振る舞いのとおりに書いた。記録だけの行は無い（どの行も
合 か 否）。

打つ順: 準備 4 で前の版を外す → SC1（入れる）→ SC4（スタートメニューの設定のショートカットとメモ帳）→
SC9（Edge）→ SC5（Notepad++ の 32 ビット版）→ SC10（ストアアプリ）→ SC3（入れ直し）→ SC2（削除）。表は
この順に並べてある。上から打つ。

- **準備**: 準備 1・2・4〜10 を使う。準備 3 の辞書は setup.exe に入っているので作らない。辞書・サーバ・
  TIP は手で置かず、サーバも手で起こさない。準備 8（Notepad++ の 32 ビット版と選んだストアアプリ）は M025 で
  済ませたものをそのまま使う。
- **UAC**: 作者の環境（WinBoat の Windows 11）は UAC が切れているので、setup.exe の実行・入れ直し・
  インストールされているアプリの一覧からの削除で、管理者の確認（UAC のダイアログ）は出ない。UAC が有効な
  環境では、そこで管理者の確認が出て、許可すると進む。スタートメニューの「Sekka の設定」は、UAC の有無に
  よらず管理者の確認を出さない。UAC の状態は記録欄に書く。
- **学習の注**: 確定と登録はユーザー辞書に学習され、同じ読みの第1候補が変わる。`%APPDATA%\Sekka\user-dict.db`
  は M023〜M026 の確認のものが残っていて、setup.exe で入れた版もそれを使うので、空のユーザー辞書とは
  限らない。そのため変換の期待は特定の語でなく「その時の第1候補」に対して判定する（M023〜M026 の表も同じ）。
  表に書いた語（漢字・感じ など）は、空のユーザー辞書とフル辞書（準備 3）での例である。
- **フォーカスの注**: TIP は、フォーカスが別の窓（インストーラ・スタートメニュー・設定のダイアログ・タスク
  マネージャー・PowerShell）に移ると composition を終える。別の窓を触った後は、打つアプリの本文（テキスト欄）を
  クリックし直してから打つ。
- **Notepad++ の注**: Notepad++ は準備 8 のとおり入力補完を切っておく（有効だと、確定した語の後の Tab・Enter が
  補完の一覧に使われ、Sekka の不具合と見分けられない）。
- **Enter の期待**: 変換中（プリエディットがある状態）の Enter 1 回で、その時の第1候補（または選んだ候補）が
  確定し、続けて改行が1つ入る（Enter はアプリにも届く。fcitx5-sekka の docs/usage.md の Enter の仕様）。単語登録の
  Enter は登録を終えるだけで、改行は入らない。
- **設定**: `M027-SC4-5` の後は設定が既定値でなくなる。`M027-SC9-1` の前に準備 10 の「既定値から始める」で
  戻す。以後の行は、行に書いたときだけダイアログで設定を変える。ダイアログは `sekka-settings.exe` を直接
  起こさず、スタートメニューの「Sekka の設定」から開く。設定は設定のダイアログで変え（読むのはサーバの
  `%APPDATA%\Sekka\config.json` だけ）、辞書は setup.exe がサーバの隣に置いたものを使う。TIP のための
  ファイルやレジストリを手で置く・書く手順は無い。
- **M023〜M026 の表を打ち直す行**（`M027-SC4-2`〜`M027-SC4-5`・`M027-SC9-2`〜`M027-SC9-5`・`M027-SC5-1`・
  `M027-SC10-2`）: 行に挙げた元の表の行を、その表の期待のとおりに打つ。全行が期待どおりなら 合、どれかが
  否なら 否 とし、否の行の id と何が起きたかを備考に書く。元の表の合否の欄には書かない（M023〜M026 の記録の
  まま残す）。手で置く・`regsvr32` で登録する・HKCU の Run に書く・ファイルを入れ替える行（「確認の表」の
  `SC2-1`〜`SC2-3`・`E2`・`N5`、`M024-E14`、`M026-E16`）は打たない（入れる・削除する・入れ直すは SC1〜SC3 の
  行で確かめる）。
- 否のときは、何が起きたか（画面の文、エラーのダイアログ、知らせの文、プリエディットの形、PowerShell の
  出力）を備考に書く。
- 表を打ち終わると Sekka は削除されている（`M027-SC2-1`〜`M027-SC2-3`）。使い続けるときは、準備 5 のとおり
  setup.exe でもう一度入れる。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| M027-SC1-1 | 準備 4 で前の版（手で入れた M023〜M026 の版、または M027 の wave 1 の setup.exe で入れた版）を外した後、準備 4 の C の PowerShell を打ち、設定 → 時刻と言語 → 言語と地域 → 日本語 → 言語のオプション → キーボード の一覧と、メモ帳の `Win+Space` の一覧を見る | `Test-Path` が `False` の2行、HKLM と HKCU の Run の値と `sekka-server.exe` のプロセスは何も出ず、`Test-Path "$env:APPDATA\Sekka"` は `True`（ユーザー辞書と設定は残る）。どちらの一覧にも Sekka が無い。既定の入力方式（Microsoft IME など）は変わらない | 合 | 準備 4 の A（wave 1 の setup.exe で入れた版をインストールされているアプリの一覧から削除して再起動）の後、C の `Test-Path` は `True`・`False`。再起動の後も空の `C:\Program Files\Sekka` が残っていた（`ls -Force` は何も出さない）ので `Remove-Item -Force "C:\Program Files\Sekka"` で消し、`Test-Path` は `False`・`False` になった（作者の報告「空のフォルダが残っていたので消した」）。wave 1 のアンインストーラは T007 より前のもの。M027 のアンインストーラでは `M027-SC2-3` で空のフォルダは残らなかった |
| M027-SC1-2 | この run の setup.exe（準備 2、`Unblock-File` 済み）をダブルクリックで実行し、画面に従って進める（ライセンスの画面で「同意する」を選んで「次へ」、「インストール」、「完了」）。SmartScreen が出たら「詳細情報」→「実行」 | 管理者の確認は出ない（UAC が切れている。UAC が有効な環境では確認の後に進む）。最初の方にライセンスの画面が出て、GPL-3.0-or-later の本文（GNU GENERAL PUBLIC LICENSE Version 3 の文）が出る。同意しないと「次へ」が押せない。エラーのダイアログ無しに終わり、終わりの画面に「入力方式の一覧に Sekka が出ないときは、サインインし直してください。」の案内が出る。再起動は求められない（前の版を外したので使用中のファイルが無い） | 合 |  |
| M027-SC1-3 | PowerShell で `Get-ChildItem "C:\Program Files\Sekka", "C:\Program Files (x86)\Sekka" \| Select-Object FullName` を打つ | `C:\Program Files\Sekka` に `sekka_tip.dll`・`sekka-server.exe`・`sekka-settings.exe`・`master-dict.db`・`LICENSE`・`DICTIONARY` の6つ（と `unins000.exe`・`unins000.dat`）があり、`C:\Program Files (x86)\Sekka` に `sekka_tip.dll` がある。辞書は手で置いていない | 合 |  |
| M027-SC1-4 | 入れた直後（サインインし直す前、サーバを手で起こさずに）、管理者の PowerShell で準備 7 の2行（HKLM の Run の値と `Get-Process sekka-server -IncludeUserName`）を打つ | HKLM の Run の値が `"C:\Program Files\Sekka\sekka-server.exe"`（二重引用符を含む）。`sekka-server.exe` が自分の利用者名で1つ動いている（setup.exe が最後に起こした） | 合 |  |
| M027-SC1-5 | 設定 → 時刻と言語 → 言語と地域 → 日本語 → 言語のオプション → キーボード の一覧と、メモ帳を開いて `Win+Space` の一覧を見る（Sekka が出ていなければ、終わりの画面の案内どおりサインインし直してからもう一度見る） | 日本語の下に Sekka が1つだけ出て、`Win+Space` で選べる。既定の入力方式は変わらない。サインインし直したかどうかを備考に書く | 合 | サインインし直した: はい（サインインし直した後の一覧に Sekka が出た） |
| M027-SC1-6 | メモ帳の本文をクリックして `Win+Space` で Sekka を選び、`Kanji` + Ctrl-J、Enter | Ctrl-J でその時の第1候補（空のユーザー辞書なら 漢字）がプリエディットに出て、Enter 1 回で確定し、改行が1つ入る | 合 |  |
| M027-SC1-7 | サインアウトしてサインインし直す。手でサーバを起こさずに、タスク マネージャーの詳細に `sekka-server.exe` が出るのを待ってから、メモ帳を開いて Sekka を選び `Kanji` + Ctrl-J、Enter | `sekka-server.exe` が自分の利用者名で1つ動いている（HKLM の Run で起きた）。最初の打鍵から変換でき（英字がそのまま入らず、知らせも出ない）、その時の第1候補が Enter 1 回で確定して改行が1つ入る。`sekka-server.exe` が出る前に打ってしまったときは、英字のまま入り知らせが1回出る（備考に書く）。1分ほど待っても出なければ否 | 合 |  |
| M027-SC4-1 | メモ帳を開いたまま、スタート → すべてのアプリ → 「Sekka の設定」を開く（変換キーの一覧が `Control+j` だけでなければ、先に準備 10 の「既定値から始める」を行う）。一覧の `Control+j` を選んで「削除」、「キーを押して追加」を押して Ctrl+O を押し（一覧が `Control+o` だけ）、「保存」。メモ帳の本文をクリックし（開き直さない）、`Kanji` + Ctrl-O、Enter。続けてダイアログで `Control+o` を「削除」、「キーを押して追加」で Ctrl+J を足して（一覧が `Control+j` だけ）「保存」し、メモ帳で `Kanji` + Ctrl-J、Enter | 「Sekka の設定」は管理者の確認を出さずに開き（窓のタイトル「Sekka の設定」）、今の設定が出る。保存の結果の行は2回とも「保存しました。次の打鍵から効きます。」。`Kanji` + Ctrl-O でその時の第1候補（変換対象の太い下線）になり、メモ帳の「開く」のダイアログは出ず、Enter 1 回で確定して改行が1つ入る。戻した後の `Kanji` + Ctrl-J も同じく変換でき、Enter 1 回で確定して改行が1つ入る | 合 |  |
| M027-SC4-2 | 「確認の表」（M023）のメモ帳の行（`SC3-1`〜`SC3-4`・`SC5-1`・`SC5-3`・`E7`・`SC6-1`〜`SC6-3`）をメモ帳で打つ | 各行がその表の期待どおり（変換と確定、確定の後の改行と Tab、Ctrl・Alt のキーの素通し、順序、サーバを終了させたときの知らせと TIP によるサーバの起こし直し） | 合 |  |
| M027-SC4-3 | 「M024 の確認の表」のメモ帳の行（`M024-SC1-1`・`M024-SC1-2`、`M024-SC2-1`〜`M024-SC4-2` のメモ帳の分、`M024-E8`・`M024-E9`）をメモ帳で打つ | 各行がその表の期待どおり（候補ウィンドウとラベル・クリックでの確定、選び直し、文字種の切り替え、取消〔Esc・Ctrl-G・BackSpace〕、ヒント、表示属性の下線、ガイド） | 合 |  |
| M027-SC4-4 | 「M025 の確認の表」のメモ帳の行（`M025-E1`・`M025-SC1-1`〜`M025-SC1-4`・`M025-E2`・`M025-E3`・`M025-SC2-1` のメモ帳の手順・`M025-SC4-1`）と、「M025 の IMM32 の確認の表」の `M025-IMM-5` をメモ帳で打つ | 各行がその表の期待どおり（単語登録〔Ctrl-R〕の表示・取消〔Esc・Ctrl-G〕・入れ子・空の語、フォーカスが移ったときに登録されないこと、サーバを起こし直した後も登録と学習が残ること、確定の後の改行と Tab） | 合 |  |
| M027-SC4-5 | 「M026 の確認の表」の前書きのとおり準備 10 の「既定値から始める」を行い、その表のメモ帳とダイアログの行（`M026-SC5-1`〜`M026-SC5-4`・`M026-SC1-1`〜`M026-SC1-4`・`M026-E3`・`M026-N7`・`M026-SC2-1`・`M026-SC2-2`・`M026-E6`・`M026-SC3-1`・`M026-E8`・`M026-SC4-1`・`M026-SC4-2`）を表の順にメモ帳で打つ。ダイアログはスタートメニューの「Sekka の設定」から開く | 各行がその表の期待どおり（設定の既定値と不正な値の知らせ、ダイアログで変えた変換キー・辞書のパス・選択キー・候補の配置が次の打鍵から効くこと、SandS、sticky shift、ヒント）。ダイアログを開くときに管理者の確認は出ない | 合 |  |
| M027-SC9-1 | 準備 10 の「既定値から始める」で設定を既定値に戻す。Sekka を切った状態で Edge のアドレスバーに `data:text/html,<textarea autofocus></textarea>` を入れて開き、テキスト欄をクリックして Sekka を選ぶ。`Kanji` + Ctrl-J、Enter、`kanJi` + Ctrl-J、Enter | `Kanji` + Ctrl-J でその時の第1候補（空のユーザー辞書なら 漢字）、`kanJi` + Ctrl-J でその時の第1候補（空のユーザー辞書なら 感じ）がプリエディットに出て、それぞれ Enter 1 回で確定し、改行が1つ入る | 合 |  |
| M027-SC9-2 | 「確認の表」（M023）の Edge の行（`SC4-1`〜`SC4-8`〔アドレスバーとテキスト欄〕・`SC5-2`・`SC5-4`）を Edge で打つ | 各行がその表の期待どおり（アドレスバーでは確定の後に移動〔検索〕が起き、テキスト欄では改行が1つ入る。Tab は確定の後に届き、Ctrl・Alt のキーは素通しされる） | 合 |  |
| M027-SC9-3 | 「M024 の確認の表」の Edge の行（`M024-SC2-1`〜`M024-SC4-2` の Edge の分と `M024-SC5-1`）を `M027-SC9-1` のテキスト欄で打つ | 各行がその表の期待どおり（候補ウィンドウとラベルでの確定、選び直し、文字種の切り替え、取消、ヒント、表示属性の下線、ガイド） | 合 |  |
| M027-SC9-4 | 「M025 の確認の表」の `M025-SC2-1` の Edge の手順（メモ帳の手順は `M027-SC4-4` で済ませたもの）と、「M025 の IMM32 の確認の表」の `M025-IMM-6` を Edge のテキスト欄で打つ | その表の期待どおり（メモ帳で Ctrl-R で登録した語と学習した語が Edge でもその時の第1候補に出る。確定の後の改行と Tab） | 合 |  |
| M027-SC9-5 | ダイアログ（「Sekka の設定」）で SandS にチェックを入れ、sticky shift のキーを `;`（`semicolon`）にして「保存」した後、「M026 の確認の表」の Edge の行（`M026-SC2-3`・`M026-SC3-2`）を Edge のテキスト欄で打つ。打ち終わったら準備 10 の「既定値から始める」で戻す | 各行がその表の期待どおり（SandS と sticky shift が Edge でもメモ帳と同じ結果になる） | 合 |  |
| M027-SC5-1 | Notepad++ の 32 ビット版（準備 8、入力補完を切ったもの）の新しいタブで、「M025 の確認の表」の Notepad++ の行（`M025-SC2-2`・`M025-SC3-1`・`M025-SC3-3`・`M025-E9`・`M025-SC5-2`）と「M025 の IMM32 の確認の表」の `M025-IMM-1`・`M025-IMM-2` を打つ（M025 の成功基準 2）。読み込まれるのは setup.exe が `C:\Program Files (x86)\Sekka` に置いた x86 の TIP | 各行がその表の期待どおり（その時の第1候補への変換、Enter 1 回で確定して改行が1つ入る、Tab が確定の後に入る、Ctrl-S・Alt-F の素通し、サーバを終了させた後に x86 の TIP が `C:\Program Files\Sekka\sekka-server.exe` を起こす、`notepad++.exe` が 32 ビット）。`M025-SC2-2` では、メモ帳で登録・学習した語が Notepad++ でもその時の第1候補に出る | 合 |  |
| M027-SC5-2 | ダイアログ（「Sekka の設定」）で SandS にチェックを入れて「保存」した後、Notepad++ の 32 ビット版の新しいタブで `M026-E7` の打鍵（`M026-SC2-1`・`M026-SC2-2` と同じ打鍵と、`kanji` を置いたままの Space のタップ）を打つ。打ち終わったら準備 10 の「既定値から始める」で戻す | メモ帳と同じ（M026 E7 の合否をここで問う）: Space を押したまま `k` を押して離すとプリエディットが `K` で空白は入らず、`anji` + Ctrl-J でその時の第1候補になり、Enter 1 回で確定して改行が1つ入る。プリエディットが無いときの Space のタップは空白が1つだけ（押しっぱなしのリピートでも1つ）。`kanji` を置いたままのタップは、プリエディットが確定した後に空白が1つだけ入る（確定した文字の前に入らない、2つ入らない）。空白の数と位置を備考に書く | 合 | 空白の数と位置: 期待どおり（作者の報告） |
| M027-SC10-1 | サインアウトしてサインインし直す。ほかのアプリで何も打たずに、タスク マネージャーの詳細に `sekka-server.exe` が出た（HKLM の Run でサーバが起きた）のを見てから、準備 8 で選んだストアアプリ（付箋）を開いて Sekka を選び、`Kanji` + Ctrl-J、Enter | 最初の打鍵から変換できる（ストアアプリの TIP はサーバを起こさないので、Run で起きたサーバにつながる。英字がそのまま入らず、知らせも出ない）。その時の第1候補が Enter 1 回で確定し、改行が1つ入る（1行の欄なら、そのアプリの Enter の働きが起きる）。`sekka-server.exe` が出る前に打ってしまったときは、英字のまま入り知らせが1回出る（備考に書く） | 合 |  |
| M027-SC10-2 | 「M025 の確認の表」のストアアプリの行（`M025-SC2-3`・`M025-SC2-4`・`M025-SC3-2`・`M025-SC5-1`）と「M025 の IMM32 の確認の表」の `M025-IMM-7` を、選んだストアアプリで打つ（M025 の成功基準 3） | 各行がその表の期待どおり（ストアアプリでの変換と確定、Ctrl-R の登録と学習がメモ帳・Notepad++ と共有されること、Process Explorer の `Integrity Level` 列が `AppContainer` で変換できること）。設定と辞書はサーバだけが読み、ストアアプリのための手の作業（ファイルを置く・レジストリに書く）は要らない | 合 |  |
| M027-SC3-1 | メモ帳で `Ishika` + Ctrl-J（その時の第1候補を控える）、Ctrl-R、`Ishi` + Ctrl-J、`Ka` + Ctrl-J、Enter（組み立てた語を控える）。続けて `Ishika` + Ctrl-J、Enter。最後の確定から1秒以上待つ | Ctrl-R で composition に いしか、ポップアップに `登録 ` と組み立て中の語が出る。Enter で組み立てた語が登録され、composition がその語に替わって確定する（改行は入らない）。次の `Ishika` + Ctrl-J でその語がその時の第1候補に出て、Enter 1 回で確定して改行が1つ入る | 合 |  |
| M027-SC3-2 | メモ帳を開いたまま（サーバが動いたまま、TIP が読み込まれたまま）、`M027-SC1-2` と同じ setup.exe をもう一度実行し、画面に従って進める。終わりの画面で再起動を求められたら、案内の文を控えてから再起動する | 管理者の確認は出ない（UAC が切れている）。エラーのダイアログ無しに終わる（失敗しない。サーバは `--stop` で止められてから置き換わる）。メモ帳などが読み込んでいる TIP の DLL は再起動のときに置き換わると案内され、終わりの画面で再起動を求められる。案内の文を備考に書く | 合 | 再起動を求められた。案内の文は控えていない |
| M027-SC3-3 | 再起動の後、サインインしてタスク マネージャーの詳細に `sekka-server.exe` が出るのを待ち、メモ帳を開いて Sekka を選び `Ishika` + Ctrl-J、Enter、`Kanji` + Ctrl-J、Enter | `sekka-server.exe` が自分の利用者名で1つ動いている（HKLM の Run）。`Ishika` + Ctrl-J のその時の第1候補が `M027-SC3-1` で登録した語（入れ直しでサーバを止めても、登録した語が残る）。`Kanji` + Ctrl-J はその時の第1候補になる。どちらも Enter 1 回で確定して改行が1つ入る | 合 |  |
| M027-SC2-1 | `Get-Process sekka-server` でサーバが1つ動いていることを見て、メモ帳を開いて Sekka を選び1語変換して確定した状態で、設定 → アプリ → インストールされているアプリ で「Sekka」の「…」→「アンインストール」を選び、確認に「はい」。再起動を求められたら、案内の文を控えて「いいえ」（後で再起動する）を選ぶ | 管理者の確認は出ない（UAC が切れている）。エラーのダイアログ無しに終わる。メモ帳が読み込んでいる TIP の DLL があるので、再起動のときに消すと案内され、再起動を求められる（案内の文を備考に書く）。インストールされているアプリの一覧から Sekka が消える | 合 | 再起動を求められた。案内の文は控えていない |
| M027-SC2-2 | 再起動する前に、PowerShell で `Get-Process sekka-server -ErrorAction SilentlyContinue` と `Get-ItemProperty -Path 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka -ErrorAction SilentlyContinue` を打つ。設定のキーボードの一覧と、メモ帳を閉じて開き直した `Win+Space` の一覧を見る | どちらのコマンドも何も出ない（`sekka-server.exe` は止まった〔`--stop` か強制終了〕、HKLM の Run の値は消えた）。どちらの一覧からも Sekka が消えている。既定の入力方式（Microsoft IME など）は変わらない | 合 |  |
| M027-SC2-3 | 再起動し（求められなかったときも再起動する）、サインインした後に PowerShell で `Test-Path "C:\Program Files\Sekka", "C:\Program Files (x86)\Sekka"`、`Get-ChildItem "$env:APPDATA\Sekka"`、`Get-Process sekka-server -ErrorAction SilentlyContinue` を打つ | `Test-Path` が `False` の2行（Program Files と Program Files (x86) の下に Sekka のファイルが無い。空のフォルダが残っていたら備考に書き、Sekka のファイルが無ければ 合）。`%APPDATA%\Sekka` に `user-dict.db`（と `config.json`）が残る（ユーザー辞書と設定は消えない）。サインインしてもサーバは起きない（最後のコマンドは何も出ない） | 合 | 空のフォルダ: 無し |

## M028 のリリースの確かめ

M028 の成功基準 SC2 を確かめる。M027 の確認で入れた版（同じ 0.1.0）をインストールされているアプリの一覧から
削除した後に、公開リポジトリ windows-sekka のリリースのページ（タグ `v0.1.0`）から setup.exe と `SHA256SUMS`
を取り、SHA-256 が一致することを確かめてから入れ、メモ帳で変換できることを見る。期待は windows-sekka の
docs/install.md（`## 入れ方`・`## 消し方`・`## 未署名であることと警告`）と、準備 5 の setup.exe の振る舞いのとおりに
書いた。モノレポの CI の artifact（準備 2）は使わない。記録だけの行は無い（どの行も 合 か 否）。

打つ順: 削除（`M028-SC2-1`）→ リリースのページから取る（`M028-SC2-2`）→ SHA-256 を比べる（`M028-SC2-3`）→
入れる（`M028-SC2-4`）→ メモ帳で変換する（`M028-SC2-5`）。表はこの順に並べてある。上から打つ。

- **UAC**: 作者の環境（WinBoat の Windows 11）は UAC が切れているので、削除と setup.exe の実行で管理者の
  確認（UAC のダイアログ）は出ない。UAC が有効な環境では、そこで管理者の確認が出て、許可すると進む。UAC の
  状態は記録欄に書く。
- **PowerShell**: コマンドは PowerShell の書き方で書いた（コマンドプロンプトでは打たない）。UAC が切れている
  作者の環境では、普通に開いた PowerShell も管理者で、`$env:USERPROFILE` は自分の利用者のものを指す。
- **署名と警告**: リリースの setup.exe は未署名である。ダウンロードや実行のときに Edge・SmartScreen の警告が
  出たら、docs/install.md の `## 未署名であることと警告` の手順でそのファイルについてだけ越える（SmartScreen・Smart App
  Control・Defender の設定は変えない）。出なかったときは、その行の備考に「出なかった」と書いて 合 とする。
  ダウンロードしたファイルの `Unblock-File` はしない（docs/install.md の手順のとおりに入れる）。
- **学習の注**: `%APPDATA%\Sekka\user-dict.db` は M023〜M027 の確認のものが残り、入れた版もそれを使うので、
  変換の期待は特定の語でなく「その時の第1候補」に対して判定する。表に書いた 漢字 は、空のユーザー辞書と
  フル辞書での例である。
- **フォーカスの注**: TIP は、フォーカスが別の窓（インストーラ・ブラウザ・設定・PowerShell）に移ると
  composition を終える。別の窓を触った後は、メモ帳の本文をクリックし直してから打つ。
- 否のときは、何が起きたか（画面の文、エラーのダイアログ、警告の文、PowerShell の出力）を備考に書く。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| `M028-SC2-1` | Sekka を使っているアプリ（メモ帳・Edge・設定のダイアログ）を閉じ、設定 → アプリ → インストールされているアプリ で「Sekka」（M027 の確認で入れた 0.1.0）の「…」→「アンインストール」を選び、確認に「はい」。再起動を求められたら再起動する（求められなくても、再起動してから打つ）。サインインした後に PowerShell で `Test-Path "C:\Program Files\Sekka", "C:\Program Files (x86)\Sekka"` と `Test-Path "$env:APPDATA\Sekka"` を打つ | エラーのダイアログ無しに削除が終わり、インストールされているアプリの一覧から Sekka が消える。最初の `Test-Path` が `False` の2行、`$env:APPDATA\Sekka` の `Test-Path` は `True`（ユーザー辞書と設定は残る）。空の `C:\Program Files\Sekka` が残っていたら、`Remove-Item -Force "C:\Program Files\Sekka"` で消してから打ち直して `False` の2行を見て、備考に「空のフォルダが残っていたので消した」と書く（Sekka のファイルが無ければ 合） | 合 | 作者の報告「合」（追記なし。空のフォルダを消した旨の報告なし）。`Test-Path` の出力そのもの: 報告なし |
| `M028-SC2-2` | Edge で `https://github.com/YuSabo90002/windows-sekka/releases/tag/v0.1.0` を開き、Assets の `sekka-0.1.0-setup.exe` と `SHA256SUMS` を取る（保存先は既定のダウンロードのフォルダ）。ダウンロードのときに警告が出たら、docs/install.md の `## 未署名であることと警告` の手順（ダウンロードの一覧のそのファイルの「…」→「保存」→「詳細表示」→「保持する」）で、そのファイルについてだけ越える | リリースのページに `v0.1.0` のリリースがあり、Assets に `sekka-0.1.0-setup.exe` と `SHA256SUMS` がある。2つともダウンロードのフォルダに保存される。ダウンロードのときの警告の有無と文を備考に書く（出なければ「出なかった」） | 合 | 作者の報告「合（どこから保持したか: 詳細情報の窓／ダウンロード一覧の「…」）」。保持の道は、後の作者の答え「詳細情報の窓から保持」のとおり、Edge の警告の窓の「詳細情報」から保持した。ダウンロードのときに Edge の警告が出た（作者のスクリーンショットから書き写す）: 「sekka-0.1.0-setup.exeを開く前に、信頼できることを確認してください」「このファイルは一般的にダウンロードされていないため、Microsoft Defender SmartScreen はこのファイルが安全かどうかを確認できませんでした。ダウンロードしているファイルまたはそのソースが信頼できることを確認してから、ファイルを開いてください。」「名前: sekka-0.1.0-setup.exe」「発行元: 不明」、リンク「このアプリは安全であることを報告する」「詳細情報」 |
| `M028-SC2-3` | PowerShell で `Get-FileHash "$env:USERPROFILE\Downloads\sekka-0.1.0-setup.exe" -Algorithm SHA256` と `Get-Content "$env:USERPROFILE\Downloads\SHA256SUMS"` を打つ | `Get-FileHash` の `Hash` の値が、`SHA256SUMS` の `sekka-0.1.0-setup.exe` の行の16進の値と一致する（大文字と小文字の違いは無視する）。一致しなければ 否 とし、setup.exe は実行せずに消して止める（両方の値を備考に書く） | 合 | 作者の報告「合 (F2D202A00F5A98F03C2A1218E7E64252047BF54F87CB9480E9841C799B76FF94）」。`Get-FileHash` の値 `F2D202A00F5A98F03C2A1218E7E64252047BF54F87CB9480E9841C799B76FF94`。`SHA256SUMS` の値は同じハッシュの小文字で、大文字と小文字の違いを除いて一致 |
| `M028-SC2-4` | ダウンロードのフォルダの `sekka-0.1.0-setup.exe` をダブルクリックで実行する。SmartScreen の「Windows によって PC が保護されました」が出たら、docs/install.md の `## 未署名であることと警告` の手順（「詳細情報」→「実行」）で越える。画面に従って進める（ライセンスの画面で「同意する」を選んで「次へ」、「インストール」、「完了」） | SmartScreen が出たら「詳細情報」の後に「実行」が出て進む。出なければ備考に「出なかった」と書く（どちらも 合）。Defender が隔離したら 否 とし、そこで止めて備考に書く。管理者の確認は出ない（UAC が切れている。UAC が有効な環境では確認の後に進む）。最初の方にライセンスの画面が出て、GPL-3.0-or-later の本文（GNU GENERAL PUBLIC LICENSE Version 3 の文）が出る。エラーのダイアログ無しに終わり、終わりの画面に「入力方式の一覧に Sekka が出ないときは、サインインし直してください。」の案内が出る。再起動は求められない（M027 の版を外したので使用中のファイルが無い） | 合 | 作者の報告「合（SmartScreen: 出なかった）」。実行のときの SmartScreen: 出なかった。Defender の隔離: 報告なし |
| `M028-SC2-5` | メモ帳を開いて `Win+Space` の一覧を見る（Sekka が出ていなければ、終わりの画面の案内どおりサインインし直してからメモ帳を開き直す）。本文をクリックして Sekka を選び、`Kanji` + Ctrl-J、Enter | `Win+Space` の一覧に Sekka が1つだけ出て選べる。Ctrl-J でその時の第1候補（空のユーザー辞書なら 漢字）がプリエディットに出て、Enter 1 回で確定し、改行が1つ入る。サインインし直したかどうかを備考に書く | 合 | 作者の報告「合（サインインし直した: いいえ）」。サインインし直した: いいえ |

## 記号の選択キーの確かめ（windows-sekka 0.3.0）

選択キー（`SelectionKeys`）を英小文字・数字・記号の文字列で書けるようにした版（windows-sekka 0.3.0・
libsekka 0.16.0）を確かめる。準備 10 のとおり設定のダイアログ（`sekka-settings.exe`）を使い、各行の後に
メモ帳の本文をクリックし直してから打つ。変換の期待は「その時の第1候補」に対して判定する（表の候補の位置は
`Kou` + Ctrl-J + Ctrl-J で開いた候補ウィンドウの表示による）。終わったら選択キーを `asdfjkl` に戻して保存する。
`M026-SC5-4` の `qwerty` は、この版では正しい選択キーになる（そこでの範囲外の値の例は `QWERTY` に読み替える）。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| `SEL-1` | ダイアログを起こし、選択キーの入力欄に `aoeuhtns;` と書いて「保存」。メモ帳で `Kou` + Ctrl-J、Ctrl-J（候補ウィンドウを見る）、`;` | ダイアログの選択キーは1行の入力欄で、結果の行に「保存しました。次の打鍵から効きます。」。候補ウィンドウのラベルが `a.` `o.` `e.` `u.` `h.` `t.` `n.` `s.` `;.` の順で1ページ9件（ページの表示が出る）。`;` で9番目の候補が確定し、改行は入らない |  |  |
| `SEL-2` | 選択キーを `aoeuhtns;` のまま、メモ帳で `Kandou` + Ctrl-J（第1候補の表示）、`;`、`aida` + Ctrl-J、Enter | 第1候補の表示中の `;` は今のままヒントのキーとして働き、`Kandou;aida` の絞り込みの候補（間道 など）が出て、Enter で確定して改行が入る（ウィンドウの外の `;` は選択にならない） |  |  |
| `SEL-3` | ダイアログで sticky shift のキーを `;` にして「保存」（選択キーは `aoeuhtns;` のまま）。メモ帳で `Kou` + Ctrl-J、Ctrl-J、`;`。続けて `;`、`k`、`a`、Enter | 候補ウィンドウの中の `;` は9番目の候補を確定する（sticky shift にならない）。ウィンドウの外の `;` `k` `a` は今のまま `Ka`（大文字の K）になる。終わったらダイアログで sticky shift のキーを「消す」で `なし` に戻して保存する |  |  |
| `SEL-4` | 選択キーの入力欄に `ASDF`、次に `as df`、次に `asdfa` と書いて、それぞれ「保存」。最後に `asdfjkl` に戻して「保存」 | 正しくない3つでは保存されず、結果の行に「選択キー（SelectionKeys） が正しくないので保存しませんでした。選択キーは英小文字・数字・記号（大文字とスペース以外）を重ねずに1〜10文字で書きます。」が出る。`asdfjkl` は保存される |  |  |
| `SEL-5` | ダイアログを閉じた状態で、PowerShell で `Set-Content -Encoding utf8 -Path "$env:APPDATA\Sekka\config.json" -Value '{"SelectionKeys": "ASDF"}'`。準備 10 のとおりサーバを起こし直す。メモ帳で `Kou` + Ctrl-J、Ctrl-J（ラベルを見る）、Esc、Enter。終わったら `Remove-Item "$env:APPDATA\Sekka\config.json"` で消し、サーバを起こし直す | TIP がつながり直した打鍵で、入力位置の近くのポップアップに「Sekka: 設定（config.json）の SelectionKeys が正しくないので既定値を使っています」が1回出る。候補ウィンドウのラベルは既定の `asdfjkl`（1ページ7件） |  |  |

## アイコンの確かめ（windows-sekka 0.3.1）

Sekka のアイコン（角の丸い暗い四角に赤い星）を入れた版（windows-sekka 0.3.1）を確かめる。0.3.0 が入った
環境に、0.3.1 の `sekka-0.3.1-setup.exe` を上から入れて確かめる。エクスプローラーが前のアイコンを覚えていて
古い絵が出るときは、サインインし直してから見直し、備考に書く。

| id | 手順 | 期待 | 合否 | 備考 |
|----|------|------|------|------|
| `ICON-1` | ダウンロードのフォルダを開いて `sekka-0.3.1-setup.exe` を見る。ダブルクリックで入れる | setup.exe が Sekka のアイコンで出る。インストーラの画面の左上（タイトルバー）にも同じアイコンが出る。エラーのダイアログ無しに終わる |  |  |
| `ICON-2` | メモ帳を開いて `Win+Space` の一覧を見る。Sekka を選んだ後に、タスクバーの右下の入力方式の表示を見る | `Win+Space` の一覧の Sekka の行に Sekka のアイコンが出る。タスクバーの表示に何が出るか（アイコン・文字）を備考に書く（モードのアイコンは持たないので、合否は一覧のアイコンで決める） |  |  |
| `ICON-3` | スタートメニューの「Sekka の設定」を見て、起こす。タスクバーと Alt+Tab を見る | スタートメニューの項目、ダイアログのタイトルバーの左上、タスクバーのボタン、Alt+Tab に Sekka のアイコンが出る |  |  |
| `ICON-4` | 設定 → アプリ → インストールされているアプリ で Sekka を見る | Sekka の行に Sekka のアイコンが出る |  |  |

## 記録欄

### M023 の記録
M023 の結果は PR #24 のコメントに記録した（この節の空欄は M023 のときのまま残す）。

作者が記入する。同じ内容を PR のコメントにも貼る。

- 日付:
- Windows のビルド番号（`winver`）:
- CI の run の URL（artifact を取った run）:
- VC++ 再頒布可能パッケージを入れていないこと（確かめた方法）:
- 確かめた PR:
- 各行の合否: 上の確認の表の「合否」の欄に書く（表ごと PR に貼る）
- 気づいたこと:

### M024 の記録

作者が記入する。同じ内容を PR のコメントにも貼る。M023 の記録は消さずに残す。

- 日付: 2026-12-10
- Windows のビルド番号（`winver`）: 25H2（OS ビルド 26200.8037、WinBoat の仮想環境）。M023 と同じ
- CI の run の URL（artifact を取った run。TIP とサーバを同じ artifact から取ったこと）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48338862272 （head 32f4fec）。`sekka_tip.dll` と `sekka-server.exe` は同じ artifact（`windows-sekka-x64`）から取った。M024-E14 の確かめの間だけ、表の手順どおりサーバをわざと M023 の版（プロトコル版 1、https://github.com/YuSabo90002/sekka-workspace/actions/runs/47939244866 の artifact）に替え、確かめた後に同じ artifact の版に戻した
- 確かめた PR: PR #26（Windows の CI を回した draft PR）と、統合で作る milestone の PR
- 各行の合否: 上の「M024 の確認の表」の「合否」の欄に書く（表ごと PR に貼る）。確かめた表の版は c907897 で、20行すべて 合
- 「確認の表」（M023）の行を確かめ直したなら、その合否: 確かめ直していない
- 気づいたこと: 表を上から順に打つと、前の行の確定が学習されて第1候補が変わる。そのため表の期待を「その時の第1候補」で書くように直した（T012 の学習の注）

### M025 の記録

作者が記入する。同じ内容を PR のコメントにも貼る。M023・M024 の記録は消さずに残す。

- 日付: 2026-12-10
- Windows のビルド番号（`winver`）: 26200.10248
- CI の run の URL（`windows-sekka-x64` と `windows-sekka-x86` を同じ run から取ったこと）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48404473586 （`windows-sekka-x64` と `windows-sekka-x86` を同じ run から取った）
- 選んだストアアプリ（名前と Process Explorer の `Integrity Level` 列の値、そのアプリで変換できたこと〔LPAC でないことの確かめ〕。試した順と、当てはまらなかったものの理由）: 付箋（`Microsoft.Notes.exe`、1番目に試して条件に当てはまった）。Integrity 列は AppContainer。LPAC でないことは、サーバのパイプが AC（ALL APPLICATION PACKAGES）だけを許すのに付箋で変換できたことで確かめた。3回目の確認で、Process Explorer の列の名前が `Integrity Level`（View → Select Columns → Process Image）で、付箋は AppContainer で変換できたことを確かめた
- Notepad++（版と、タスク マネージャーのプラットフォームの列で 32 ビットと出たこと）: 8.9.9.1 の 32-bit x86 版。タスク マネージャーの詳細で `notepad++.exe` が 32 ビットと出た
- HKCU の Run に登録したこと（`Get-ItemProperty` の結果）: PowerShell の `Set-ItemProperty` で登録し、`Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Sekka | Select-Object -ExpandProperty Sekka` の出力が `"C:\Program Files\Sekka\sekka-server.exe"`
- 前提 A8（Defender・SmartScreen の反応、M025 の置き方・登録・初めての起動で）: 出ない（x86 の TIP を足した M025 の置き方・登録・初めての起動で、警告も隔離も出なかった）
- 確かめた PR: PR #28（1回目の記録は https://github.com/YuSabo90002/sekka-workspace/pull/28#issuecomment-7566249631 ）
- 各行の合否: 上の「M025 の確認の表」の「合否」の欄に書く（表ごと PR に貼る）。1回目は20行のうち18行が 合、`M025-SC3-1`・`M025-SC4-2` が否（備考に残す）。再確認の4行は3回目の値で、20行すべて 合
- 気づいたこと: 連絡した3行（SC1-4・SC3-1・SC4-2）以外はすべて合。手順書の `%SystemRoot%\SysWOW64\regsvr32.exe` と `reg add` はコマンドプロンプトの書き方で PowerShell ではそのまま打てない（`& "$env:SystemRoot\SysWOW64\regsvr32.exe" ...`・`Set-ItemProperty` で行った）。準備 8 の LPAC の見分け方は誤り（いずれも手順書を直した）
- 再確認（IMM32 の直しの後、案A）の日付: 2026-12-11
- 再確認（案A）の CI の run の URL（`windows-sekka-x64` と `windows-sekka-x86`〔診断アプリを含む〕を同じ run から取ったこと）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48564363146 の artifact（案A の直しと診断アプリ）
- 再確認（案A）の Windows のビルド番号（`winver`）: 報告なし
- 再確認（案A）した行と合否: 「M025 の IMM32 の確認の表」の合否の欄と、「M025 の確認の表」の再確認の行の合否・備考に書く（1回目の否は備考に残す）。`M025-IMM-1` 否・`M025-SC3-1` 否（「Enter を押すと変換後の文字が下へずれるように見える」。Notepad++ の 32 ビット版で、Enter の改行が確定した語の前に入った）。ほかの行（`M025-IMM-2`〜`M025-IMM-7`、`M025-SC3-3`・`M025-SC4-2`・`M025-SC5-1`）は報告なし。裁定（2026-12-11）「(1) 案B を実装するが、corvusSKKのIMM32用実装とか参考にならんだろうか」で案B に直した
- 診断アプリの記録（案A）: M025-IMM-4 の備考に書いた（`Kanji` + Ctrl-J、Tab の記録、行 106〜116）。M025-IMM-3 の場面の記録は報告なし
- 3回目の確認（案B の直しの後）の日付: 2026-12-11
- 3回目の確認の CI の run の URL（`windows-sekka-x64` と `windows-sekka-x86`〔診断アプリを含む〕を同じ run から取ったこと）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48785436791 （#83、head af18308。`windows-sekka-x64` と `windows-sekka-x86`〔診断アプリを含む〕を同じ run から取った）
- 3回目の確認の Windows のビルド番号（`winver`）: 26200.10248
- 3回目の確認した行と合否: 「M025 の IMM32 の確認の表」の合否の欄と、「M025 の確認の表」の再確認の行の合否・備考に書く（1回目・2回目の否は備考に残す）。IMM32 の表の7行と、再確認の4行（`M025-SC3-1`・`M025-SC3-3`・`M025-SC4-2`・`M025-SC5-1`）の11行すべて 合
- 3回目の診断アプリの記録: M025-IMM-3・M025-IMM-4 の備考に書く（2回目〔案A〕の記録と並べる）。M025-IMM-3 は `text:` の行（`漢字<CR>…`）、M025-IMM-4 は Tab の押下から後の行（487〜499）
- 3回目の確認の気づいたこと: 診断アプリでは返したキーが確定の結果の後にちょうど1組届いた（M025-IMM-4）。Notepad++ は入力補完が有効だと、語が先に入った後の Tab・Enter を補完の選択に使う。手順書の Process Explorer の列の名前は「Integrity」ではなく「Integrity Level」（手順書の準備 8 に入力補完を切る手順を足し、列の名前を `Integrity Level` に直した）。3回目の確認の後に、CUAS の文脈で確定の書き込みが失敗したときに、返すと決めたキーの記録が残る不具合を直した。書き込みが成功する通常の経路は変わらないので、3回目の記録はそのまま有効で、4回目の確認はしない

### M026 の先行確認の記録

作者の報告をもとに書き写す。「M026 の SandS の先行確認」の表の結果を残す。M023〜M025 の記録は消さずに
残す。

- 日付: 2026-12-12
- Windows のビルド番号（`winver`）: 26200.10248
- CI の run の URL（`windows-sekka-x64` と `windows-sekka-x86` の3つとも同じ run から取ったこと）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48827292243 （head ac9fb52、T012 の land の後のやり直しの run。`windows-sekka-x64` と `windows-sekka-x86` を同じ run から取った）。仮想環境は WinBoat の Windows 11
- config.json の書き方（打ったコマンドと `Get-Content` の出力）: 報告なし
- 各行の合否: 上の「M026 の SandS の先行確認」の表の「合否」の欄に書く。やり直しの確認で7行すべて 合
- 気づいたこと: なし（作者の報告）。最初の先行確認（https://github.com/YuSabo90002/sekka-workspace/actions/runs/48816601269 、head 4bec83e の artifact）は否だった（作者の言葉〔2026-12-12〕「スペース押下状態で文字を入力した後、その後の全ての文字(確定後も含めて)が大文字固定に成る。」。TIP がキーの離しを文字なしで送っていたので、Space の離しが libsekka に届かなかった）。T012（3ea183c、離しにも押しと同じ文字を載せる直し）の後に、上の run の artifact でやり直した

### M026 の記録

作者の報告をもとに書き写す。「M026 の確認の表」の結果を残す。M023〜M025 の記録と M026 の先行確認の記録は
消さずに残す。

- 日付: 2026-12-12
- Windows のビルド番号（`winver`）: 26200.10248（WinBoat の Windows 11 の仮想環境、UAC は切れている）
- CI の run の URL（4つのファイル〔x64 の `sekka_tip.dll`・`sekka-server.exe`・`sekka-settings.exe`、x86 の `sekka_tip.dll`〕を同じ run から取ったこと）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48906802794 （head 058801b。4つのファイルを同じ run から取った。その後のコミット T009・T010 は文書だけの変更）
- 入れ替えの順（準備 11 のとおりに入れ替えたこと、3 の版の混ざりの結果）: 準備 11 の順で入れ替えた（`M026-E16` 合）。3 では英字がそのまま入り、知らせが1回出た。入れ替えの後は変換できた。それ以上の詳しいこと: 報告なし
- Notepad++ の Space のタップ（M026-E7、記録だけ）: 各テストの期待値の通り（作者の報告。参考に書いたメモ帳と同じ結果）
- 各行の合否: 上の「M026 の確認の表」の「合否」の欄に書く。`M026-E7`（記録だけ）を除く20行すべて 合。`M026-E3`・`M026-N7` は確認の中の裁定（2026-12-12）で合とし、期待を作りに合わせて直した（備考に作者の観察と裁定を残す）
- 気づいたこと: なし（作者の報告）

### M027 の先行確認の記録

作者の報告をもとに書き写す。「M027 のインストーラの先行確認」の表の結果を残す。M023〜M026 の記録は消さずに
残す。

- 日付: 2026-12-12
- Windows のビルド番号（`winver`）: 26200.10248
- CI の run の URL（setup.exe を取った run）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48927210386 （head 8beede4、T010 の land の後の run。artifact `windows-sekka-setup`）
- UAC の状態: 報告なし
- 手で入れた版を外したこと（準備 A）: `M027-W1-1` 合（作者の報告）。それ以上の詳しいこと: 報告なし
- SmartScreen・Defender の反応: 作者の報告なし
- 各行の合否: 上の「M027 のインストーラの先行確認」の表の「合否」の欄に書く。9行すべて 合。`M027-W1-5` の「サインインし直した」は未記入（備考に書く）
- 気づいたこと: なし（作者の報告）。`M027-W1-6`・`M027-W1-7`・`M027-W1-9` の期待を、Enter 1 回で第1候補を確定して改行が1つ入る（README の Enter の仕様）に直した。期待の訂正は作者の指摘による（作者の言葉〔2026-12-12〕「W1-6 は一度目のEnterの時点で確定と改行が同時に行われる。その動きの方が仕様通り」）

### M027 の記録

作者の報告をもとに書き写す。「M027 の確認の表」の結果を残す。M023〜M026 の記録と M027 の先行確認の記録は
消さずに残す。

- 日付: 2026-12-12
- Windows のビルド番号（`winver`）: 26200.10248（WinBoat の Windows 11 の仮想環境）
- CI の run の URL（setup.exe を取った run）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48936185790 （head 07ae984、wave 2 の land の後の run。artifact `windows-sekka-setup`）
- UAC の状態（切れているか）: 切れている
- 前の版を外したこと（準備 4 の A・B のどちらを行ったか、C の出力）: A（wave 1 の setup.exe で入れた版をインストールされているアプリの一覧から削除し、再起動した）。C の `Test-Path` は `True`・`False`: 再起動の後も空の `C:\Program Files\Sekka` が残っていた（`ls -Force` は何も出さない）。`Remove-Item -Force "C:\Program Files\Sekka"` で消した後の `Test-Path` は `False`・`False`。空のフォルダを残したのは T007 より前の wave 1 のアンインストーラで、M027 のアンインストーラでは `M027-SC2-3` で空のフォルダは残らなかった（空のフォルダ: 無し）
- サインインし直したこと（`M027-SC1-5` で一覧を見る前にサインインし直したか）: はい（サインインし直した後の一覧に Sekka が出た）
- 再起動の案内（入れ直しと削除。案内の文と、求められたか）: 入れ直し（`M027-SC3-2`）・削除（`M027-SC2-1`）とも再起動を求められた。案内の文は控えていない
- SmartScreen・Defender の反応: 出ない
- 各行の合否: 上の「M027 の確認の表」の「合否」の欄に書く。すべての行が 合。M023〜M026 の表を打ち直した行（`M027-SC4-2`〜`M027-SC4-5`・`M027-SC9-2`〜`M027-SC9-5`・`M027-SC5-1`・`M027-SC10-2`）は、元の表のどの行も期待どおりだった（元の表の合否の欄には書かない）
- 気づいたこと: なし（作者の報告）

### M027 の性能の記録

作者の報告をもとに書き写す。ルート CI の `windows-sekka-tsf` ジョブ（`windows-sekka TSF test host (spike,
not a gate)`、合否に入らない）のログに出る `[PERF]` の3行を、そのまま写す。行の形は次のとおり（値は 10 進、
KiB はバイト ÷ 1024 の整数、ms は小数 3 桁。`tip_delta_kib` はテスト用ホストの Sekka 有りと無しの差、
`sum_kib` はサーバの Working Set とその差の和）:

```text
[PERF] memory server_working_set_kib=<n> server_private_usage_kib=<n> host_without_sekka_kib=<n> host_with_sekka_kib=<n> tip_delta_kib=<n> sum_kib=<n> limit_kib=45000
[PERF] activate ms=<x.xxx> limit_ms=200
[PERF] latency count=23 dropped=3 median_ms=<x.xxx> max_ms=<x.xxx> limit_ms=100
```

判定（憲章 IV の Windows の数値）: memory の `sum_kib` が 45000 以下（45MB、MB は 1000 KiB と数える。
ちょうどは合）、activate の `ms` が 200 以下（ちょうどは合）、latency の `median_ms` と `max_ms` がどちらも
100 未満（ちょうどは否）。上限を超えたら止めて作者に聞く。測れなかった run には `[PERF] fail <理由>` の行が
出る。3行が出なかった run は同じコミットで再実行し、行が出た run で判定する。3回続けて出なければ止めて
作者に聞く。

- CI の run の URL（windows-sekka-tsf ジョブ）: https://github.com/YuSabo90002/sekka-workspace/actions/runs/48936185790 （head 07ae984、setup.exe を取った run と同じコミット。判定はこの run で行う）
- memory の行: `[PERF] memory server_working_set_kib=43000 server_private_usage_kib=33012 host_without_sekka_kib=13540 host_with_sekka_kib=14416 tip_delta_kib=876 sum_kib=43876 limit_kib=45000`
- activate の行: `[PERF] activate ms=7.122 limit_ms=200`
- latency の行: `[PERF] latency count=23 dropped=3 median_ms=1.811 max_ms=2.060 limit_ms=100`
- 判定: 合。memory: `tip_delta_kib` 876 = 14416 − 13540、`sum_kib` 43876 = 43000 + 876 で、45000 以下（`server_private_usage_kib` は 33012、記録だけ）。activate: 7.122ms で 200ms 以下。latency: 中央値 1.811ms・最大値 2.060ms で、どちらも 100ms 未満。参考: wave 2 の途中の run https://github.com/YuSabo90002/sekka-workspace/actions/runs/48932665246 （head b05b163）の3行は `[PERF] memory server_working_set_kib=42948 server_private_usage_kib=32884 host_without_sekka_kib=13528 host_with_sekka_kib=14400 tip_delta_kib=872 sum_kib=43820 limit_kib=45000`・`[PERF] activate ms=7.614 limit_ms=200`・`[PERF] latency count=23 dropped=3 median_ms=2.240 max_ms=2.435 limit_ms=100` で、これも上限の内

### M028 の記録

作者の報告をもとに書き写す。「M028 のリリースの確かめ」の表の結果を残す。M023〜M027 の記録は消さずに
残す。リリースの URL はタグ `v0.1.0` のリリースのページ、M027 の版を削除したことは `M028-SC2-1` の
`Test-Path` の出力、SHA-256 の値は `Get-FileHash` の値と `SHA256SUMS` の値、SmartScreen・Defender の反応は
ダウンロードと実行のときに出た警告や隔離（出なければ「出なかった」）を書く。

- 日付: 2026-12-12
- Windows のビルド番号（`winver`）: 26200.10248
- リリースの URL: https://github.com/YuSabo90002/windows-sekka/releases/tag/v0.1.0 （公開側の Release の run https://github.com/YuSabo90002/windows-sekka/actions/runs/48953516353 は success、タグ `v0.1.0` の CI の run 48953516324 も success。`master` の先頭 cb94d8e の CI の run https://github.com/YuSabo90002/windows-sekka/actions/runs/48953215983 は success。添付は `sekka-0.1.0-setup.exe`〔13487224 バイト〕と `SHA256SUMS`）
- UAC の状態: 切れている（作者の報告「無効状態」）
- M027 の版を削除したこと: `M028-SC2-1` 合（作者の報告）。`Test-Path` の出力そのもの: 報告なし
- SHA-256 の値: `Get-FileHash` の値 `F2D202A00F5A98F03C2A1218E7E64252047BF54F87CB9480E9841C799B76FF94`。`SHA256SUMS` の `sekka-0.1.0-setup.exe` の行の値は同じハッシュの小文字で、大文字と小文字の違いを除いて一致した
- SmartScreen・Defender の反応: ダウンロードのとき（`M028-SC2-2`）は Edge が「sekka-0.1.0-setup.exeを開く前に、信頼できることを確認してください」の警告を出した（Microsoft Defender SmartScreen が確認できない、発行元: 不明。文は表の備考に書き写した）。実行のとき（`M028-SC2-4`）の SmartScreen は出なかった。Defender の隔離: 報告なし
- 各行の合否: 上の「M028 のリリースの確かめ」の表の「合否」の欄に書く。5行すべて 合
- 気づいたこと: 作者の報告では なし。観察として: ダウンロードのときの Edge の警告の窓には「詳細情報」のリンクがあり、作者はそこから保持した（作者の言葉「詳細情報の窓から保持」）が、README のダウンロードの手順（ダウンロードの一覧の「…」→「保存」→「詳細表示」→「保持する」）はこの入口を挙げていない。サインインし直さずに `Win+Space` の一覧に Sekka が出た（`M028-SC2-5`）

## 前提の記録
M023 の結果は PR #24 のコメントに記録した（この節の空欄は M023 のときのまま残す）。

この milestone の最初に実物で確かめる program の前提（INTENT の成功基準 10）の結果を残す欄。
CI の run と仮想環境での手確認を見た後に作者が書き、同じ表を PR のコメントにも貼る。

- **結果**: `成り立つ`・`崩れた`・`一部` のどれかと、短い説明。空のままの行は未確認。
- **根拠**: CI の run の URL（ジョブ名とログの行）か、この手順書の確認の表の行の id。下に転記した CI の
  観測は作者が run を見て確かめ、結果の欄に書き移す。
- **作り直した決定と理由**: 前提が崩れたときに、program の SYNTHESIS（`.project/SYNTHESIS.md`）の
  どの決定（例:「プロセス構成とユーザー辞書の共有」「OnTestKeyDown への答え方」「自動テストの方法」）を
  どう作り直したかと、その理由を書く。崩れた前提を記録せずに決定を変えてはならない。成り立った行は
  `なし` と書く。

| id | 前提 | 確かめ方 | 結果 | 根拠（CI の run の URL・手順書の行） | 作り直した決定と理由 |
|----|------|----------|------|--------------------------------------|----------------------|
| A1 | Windows で libsekka のテストが通る（sled 0.34・memmap2 0.9、ユーザー辞書のロック待ちの `is_lock_contention` が ERROR_LOCK_VIOLATION を競合と見る） | ルート CI の `libsekka-windows` ジョブ（`windows-latest`）の fmt・clippy・`build --release`・`test` |  | 観測（PR #24 の先の commit be853dd、run https://github.com/YuSabo90002/sekka-workspace/actions/runs/47928555286）: `libsekka-windows` で libsekka の 608 件のテストが通った（sled・memmap2 の読み書き、ロック待ちの回帰テストを含む） |  |
| A2 | メモ帳と Edge に TIP が読み込まれ、composition が開いて確定できる | この手順書の確認の表の SC2-1〜SC2-3・SC3-1〜SC3-4・SC4-1〜SC4-8 の行 |  |  |  |
| A3 | メモ帳・Edge・AppContainer の中の TIP（クライアント）から Medium のサーバへ名前付きパイプでつながる。`[patch]` で手元の libsekka が使われる | ルート CI の `windows-sekka` ジョブの AppContainer のテスト（`server/tests/appcontainer.rs`）と `[patch]` の確かめのステップ。メモ帳・Edge は A2 の行 |  | 観測（run https://github.com/YuSabo90002/sekka-workspace/actions/runs/47928555286）: `windows-sekka` で AppContainer の中に起こしたクライアントがパイプでサーバにつながった。`[patch]` で `sekka` が手元の `libsekka/` に差し替わった |  |
| A4 | AppContainer の中から起こした子のプロセスのトークン（AppContainer のままか、整合性の段） | ルート CI の `windows-sekka` ジョブのログの `[SPIKE] child-token` の行 |  | 観測（run https://github.com/YuSabo90002/sekka-workspace/actions/runs/47928555286）: `[SPIKE] child-token appcontainer=true integrity=0x1000`（AppContainer から起こした子は AppContainer の中の Low のまま。AppContainer の TIP にサーバを起こさせない決定の裏づけ） |  |
| A5 | Test 段で TRUE・本番段で pfEaten=FALSE を返したキー（確定してから素通し）がアプリに届き、確定した文字の後に届く。速く打っても順序が入れ替わらない | この手順書の確認の表の SC3-1〜SC3-4（Enter）・SC5-1・SC5-2（Tab）・E7 の行 |  |  |  |
| A6 | プリエディットが無いときの Ctrl 付きのキー・Alt だけのキーが前面のキーシンクに届き、Sekka を使わないときと同じにアプリに届く | この手順書の確認の表の SC5-3・SC5-4 の行 |  |  |  |
| A7 | `ITfKeystrokeMgr` で打鍵を流す TSF のテスト用ホスト（`tsf-testhost`）がホスト型ランナーで安定するか、ゲートに入れたか | ルート CI の `windows-sekka-tsf` ジョブ（`continue-on-error: true`、ゲートに入れない spike）のログの `[TSF-HOST] summary ok=<n> fail=<m>` の行を、何度かの run で見比べる。ゲートに入れるなら後の milestone で `continue-on-error` を外す | 崩れた（`ITfKeystrokeMgr` に直に渡す道）。`SendInput` で打つ `--perf` の段は成り立った | 観測（2026-12-19、sekka-workspace#54）: このジョブを含む CI の run 71 件で spike の段は一度も通らなかった（直近 run https://github.com/YuSabo90002/sekka-workspace/actions/runs/50317409020 、head 3f0cb54 で `[TSF-HOST] summary ok=0 fail=8`）。`run 1..5` は WinBoat の実機でも落ちた。同じジョブの `--perf` の段（本物のキー入力を1回の `SendInput` で送り、フル辞書で 20 語×3周を変換して文書を確かめる）は直近 40 回の run で 39 回 success・失敗 0（残り1回は skipped）で、同じ run でも `[PERF] memory … sum_kib=43932 limit_kib=45000`・`[PERF] activate ms=7.268`・`[PERF] latency … median_ms=3.168 max_ms=4.154` を出した | 「自動テストの方法」の4つ目の層を、`ITfKeystrokeMgr` に直に渡す spike から `--perf` の段に替えた。直の道は `SetKeyboardState` で置いた修飾キーを TIP が読めず、テストの道具として成り立たない（実のアプリのキーは本物のキー入力で来る）。`--perf` は変換が通らないと exit 1 になり安定しているので、spike の段とそのコードを消し、ジョブの `continue-on-error` を外してゲートに入れた（憲章 II の「安定して動くときだけゲートに入れる」） |
| A8 | Defender・SmartScreen の反応（署名の無い `sekka_tip.dll`・`sekka-server.exe` を置いて `regsvr32` で登録し、メモ帳で使ったとき） | 準備 2・4・5 で、ダウンロード・展開・登録・初めての起動のときに出た警告や隔離をそのまま書く（出なければ「出ない」） |  |  |  |
| A9 | TIP の修飾の読み取り（`GetKeyState`・`GetKeyboardState`・`GetAsyncKeyState`）がメモ帳の中で Ctrl を正しく返す | Ctrl を押したメモ帳での3つの値の比較と、確認の表の SC3-1〜SC3-4・SC5-3（`windows-sekka-tsf` ジョブの Ctrl の `[TSF-HOST] diag` の行は、sekka-workspace#54 で spike の段とともに無くなった） |  |  |  |
