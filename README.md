# sb2ofmd

`sb2ofmd` は Scrapbox(Cosense) の JSON エクスポートデータを Obsidian 記法に対応した Markdown 形式に変換する CLI ツールです。

## 特徴
- ページごとの `.md` ファイルの生成
- 基本的な記法（太字、数式、インデント等）の変換
- Gyazo 等の画像自動ダウンロード（ファイルとして Attachments フォルダに保存）
- タグ(`#tag`の記法)や作成・更新日時は YAML Frontmatter に書き出し

## 前提条件

このツールは Rust 言語で記述されています。実行には Rust ツールチェーン (`cargo`) のインストールが必要です。
まだインストールしていない場合は、[公式ドキュメント](https://www.rust-lang.org/tools/install) に従ってインストールしてください。

```bash
# Rustのインストール確認
cargo --version
```

### scrapboxからのページデータエクスポート方法


1. 画面から
変換するページデータは画面からエクスポートします。
https://scrapbox.io/ にアクセスし、ログインした状態で
project settings メニューの、page-data タブより、export pages をクリックし、json ファイルをダウンロードする。プロジェクトごとに全ページをエクスポートできます。

ref.
- https://scrapbox.io/help-jp/Import_Pages_%2F_Export_Pages


2. api


connect_sidはブラウザのクッキーから取得する。

```sh
curl -H "Cookie: connect.sid={connect_sid}" \
     "https://scrapbox.io/api/page-data/export/{project_name}.json" \
     -o {project_name}.json
```

ref.
- https://scrapbox.io/scrapboxlab/Scrapbox_REST_API%E3%81%AE%E4%B8%80%E8%A6%A7

## セットアップ (Setup)

リポジトリをクローンして、プロジェクトルート (`sb2ofmd/`) でビルドを実行します。

```bash
git clone <repository_url>

# リリースビルドの作成（任意・推奨）
cargo build --release
```

## 使い方 (Usage)

Scrapbox からエクスポートした page data JSON ファイルを、入力 (input) とし、出力 (output) ディレクトリを指定して実行します。
開発モードで直接実行する場合は `cargo run` コマンドを使用します。



### 基本的な実行

```bash
cargo run -- --input-file <JSONファイルのパス> --output-dir <出力ディレクトリ>
```
例:
```bash
cargo run -- --input-file ../scraps.json --output-dir ../output_markdowns

...
📖 Reading JSON: scraps.json
  Found 209 pages in my-scraps project (exported: 2026-02-25 08:29:39)
⠠ [00:00:04] [██▒░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░] 15/209
...
```

### コマンドラインオプション

詳しい引数リストや動作オプションについては、以下のコマンドからヘルプドキュメントを確認してください：

```bash
cargo run -- --help
```

## テスト (Testing)

プロジェクトの単体テストを実行するには以下のコマンドを使用します。

```bash
cargo test
```
