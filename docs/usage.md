# windows-sekka の操作

[English version](usage.en.md)

## まず使ってみる

入力方式を Sekka に切り替えて、次のとおり打ってみてください。

| 打つキー | 出る文字 |
|---|---|
| `Nihongo` Ctrl-J | 日本語 |
| `desu` Ctrl-J | です |
| `kanJi` Ctrl-J | 感じ |

- 漢字にしたい語は**最初の文字を大文字**にし、ひらがなでよいところは小文字で打ちます。送り仮名のある語は、
  **送り仮名の始まりを大文字**にします。
- 変換した文字は、そのまま次を打てば確定します。
- 違う語が出たら、もう一度 Ctrl-J を押します。候補ウィンドウが開くので、選びたい候補のラベルのキー
  （`a` `s` `d` `f` `j` `k` `l`）を押します。
- 英語は、Ctrl-J を押さずに打ってスペースや Enter を押せば、打ったとおりに入ります。

## Windows での見え方

- **下線**: まだ確定していない文字には下線が付きます。ローマ字を打っている間は点線、変換した後は太い実線です
  （アプリによって描き方は違います）。
- **押す前の目安**: ローマ字を打っている間、いま Ctrl-J を押すと出る語が、入力位置の近くの小さな窓に
  `[日本語]` のように出ます。
- **候補ウィンドウ**: 入力位置の下に出ます。下に入らないときは上に出ます。
- **単語登録**（Ctrl-R）: 登録する読みがアプリの入力位置に、打っている語が近くの小さな窓に出ます。窓の1行目は
  「登録」、2行目が語とカーソルです。
- **辞書から消す**（Ctrl-X）: 「辞書から消す？」の問いは、入力位置の近くの小さな窓に出ます。候補ウィンドウが
  開いているときは、候補ウィンドウの上の行に出ます。

覚えた語と登録した語は、メモ帳・Edge・32 ビットのアプリ・ストアアプリのどれでも共通で、サインインし直しても
残ります。置き場所は `%APPDATA%\Sekka\user-dict.db` です。

キーの割り当てや候補の並べ方は、「Sekka の設定」で変えられます。項目は[設定](settings.md)を見てください。

## もっと詳しく

ここから先の操作は、どの版の Sekka でも同じなので、[Sekka の使い方](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md)にまとめてあります。

- [ひらがな・カタカナ・英字にする](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md#4-ひらがなカタカナ英字にする)
- [記号と数字を打つ](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md#5-記号と数字を打つ)
- [接頭辞・接尾辞を打つ](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md#6-接頭辞接尾辞を打つ)
- [ヒントで候補を絞る](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md#7-ヒントで候補を絞る)
- [単語を登録する・消す](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md#8-単語を登録する消す)
- [Shift を減らす（SandS・sticky shift）](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md#9-shift-を減らす)
- [キーの早見表](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.md#10-キーの早見表)
