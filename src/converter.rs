use crate::downloader;
use chrono::DateTime;
use regex::Regex;
use std::path::Path;

/// Unix タイムスタンプを YYYY-MM-DD に変換
fn format_date(timestamp: i64) -> String {
    let dt = DateTime::from_timestamp(timestamp, 0)
        .unwrap_or_else(|| DateTime::from_timestamp(0, 0).unwrap());
    dt.format("%Y-%m-%d").to_string()
}

/// 本文から #タグ を抽出（重複除去、出現順維持）
fn extract_tags(lines: &[String]) -> Vec<String> {
    let re = Regex::new(r"#(\S+)").unwrap();
    let mut tags: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in lines {
        // タイトル行（1行目）はスキップ
        for cap in re.captures_iter(line) {
            let tag = cap[1].to_string();
            // コメント内の # (コード行など) は除外: 先頭がスペースで code ブロック内の可能性
            // ただし末尾タグは許可
            if seen.insert(tag.clone()) {
                tags.push(tag);
            }
        }
    }
    tags
}

/// YAML Frontmatter を生成
pub fn generate_frontmatter(title: &str, created: i64, updated: i64, lines: &[String]) -> String {
    let tags = extract_tags(if lines.len() > 1 { &lines[1..] } else { &[] });
    let mut fm = String::from("---\n");
    fm.push_str(&format!("title: \"{}\"\n", title.replace('"', "\\\"")));
    if !tags.is_empty() {
        fm.push_str("tags:\n");
        for tag in &tags {
            fm.push_str(&format!("  - \"{}\"\n", tag.replace('"', "\\\"")));
        }
    }
    fm.push_str(&format!("created: {}\n", format_date(created)));
    fm.push_str(&format!("updated: {}\n", format_date(updated)));
    fm.push_str("---\n");
    fm
}

/// Scrapbox の1行を Obsidian Markdown に変換する（画像DLなし版、リンク変換のみ）
fn convert_inline(line: &str, download_images: bool) -> String {
    let mut result = line.to_string();

    // 1. アイコン記法: [名前.icon] → 名前
    let icon_re = Regex::new(r"\[([^\]]+)\.icon\]").unwrap();
    result = icon_re.replace_all(&result, "$1").to_string();

    // 2. 太字: [* テキスト] → **テキスト**
    //    [** テキスト] や [*** テキスト] も対応
    let bold_re = Regex::new(r"\[\*+ ([^\]]+)\]").unwrap();
    result = bold_re.replace_all(&result, "**$1**").to_string();

    // 3. 数式: [$ 数式] → $数式$
    let math_re = Regex::new(r"\[\$ ([^\]]+)\]").unwrap();
    result = math_re.replace_all(&result, r"$$$1$$").to_string();

    // 4. Gyazo画像リンク: [https://gyazo.com/ID] → ![[ID.png]] または元のURLなど
    let gyazo_re =
        Regex::new(r"\[{1,2}(https://(?:i\.)?gyazo\.com/[a-f0-9]+(?:\.png)?)\]{1,2}").unwrap();
    result = gyazo_re
        .replace_all(&result, |caps: &regex::Captures| {
            let url = &caps[1];
            if download_images {
                if let Some(id) = downloader::extract_gyazo_id(url) {
                    format!("![[{}.png]]", id)
                } else {
                    caps[0].to_string()
                }
            } else {
                // ダウンロードしない場合は直接表示可能な画像URLに変換
                if let Some(id) = downloader::extract_gyazo_id(url) {
                    format!("![](https://i.gyazo.com/{}.png)", id)
                } else {
                    format!("![]({})", url)
                }
            }
        })
        .to_string();

    // 5. 外部リンク: [タイトル URL] or [URL タイトル] → [タイトル](URL)
    let ext_link_re = Regex::new(r"\[([^\]]*https?://\S+[^\]]*)\]").unwrap();
    result = ext_link_re
        .replace_all(&result, |caps: &regex::Captures| {
            let content = &caps[1];
            // URL のみの場合
            if content.starts_with("http") && !content.contains(' ') {
                return format!("[{}]({})", content, content);
            }
            // [URL タイトル] or [タイトル URL]
            let parts: Vec<&str> = content.splitn(2, ' ').collect();
            if parts.len() == 2 {
                if parts[0].starts_with("http") {
                    format!("[{}]({})", parts[1], parts[0])
                } else {
                    // [タイトル URL] パターン — 末尾がURLかもしれない
                    let words: Vec<&str> = content.rsplitn(2, ' ').collect();
                    if words[0].starts_with("http") {
                        format!("[{}]({})", words[1], words[0])
                    } else {
                        format!("[{}]({})", parts[1], parts[0])
                    }
                }
            } else {
                caps[0].to_string()
            }
        })
        .to_string();

    // 6. 内部リンク: [ページ名] → [[ページ名]]
    //    ただし既に変換済みの ![[...]] や [[...]] はスキップ
    //    また [* ], [$ ], [http...] も既に処理済みなのでスキップ
    let internal_re = Regex::new(r"(!?\[\[.*?\]\])|(\[.*?\]\(.*?\))|\[([^\[\]]+)\]").unwrap();
    result = internal_re
        .replace_all(&result, |caps: &regex::Captures| {
            if let Some(m) = caps.get(1) {
                m.as_str().to_string()
            } else if let Some(m) = caps.get(2) {
                m.as_str().to_string()
            } else if let Some(inner_match) = caps.get(3) {
                let inner = inner_match.as_str();
                // 既に処理済みのパターンはそのまま
                if inner.starts_with('*')
                    || inner.starts_with('$')
                    || inner.starts_with("http")
                    || inner.ends_with(".icon")
                {
                    format!("[{}]", inner)
                } else {
                    format!("[[{}]]", inner)
                }
            } else {
                caps[0].to_string()
            }
        })
        .to_string();

    // 7. #タグ を除去（frontmatter に集約したため）
    let tag_re = Regex::new(r"\s*#(\S+)").unwrap();
    // 行全体がタグのみの場合は空文字に。部分的なタグは除去。
    result = tag_re.replace_all(&result, "").to_string();

    result
}

/// インデント（先頭スペース/タブ）をリスト記号に変換
fn convert_indent(line: &str) -> String {
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return String::new();
    }

    let indent_chars: usize = line.len() - trimmed.len();
    if indent_chars == 0 {
        return line.to_string();
    }

    // Scrapbox: 1スペース = 1レベル, 1タブ = 1レベル
    let level = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();

    // Obsidian: 各レベルに 2スペース + "- "
    let indent = "  ".repeat(level.saturating_sub(1));
    format!("{}- {}", indent, trimmed)
}

/// ページ全体の lines を変換してMarkdown文字列にする
pub fn convert_page(
    title: &str,
    created: i64,
    updated: i64,
    lines: &[String],
    attachments_dir: &Path,
    download_images: bool,
) -> String {
    let mut output = generate_frontmatter(title, created, updated, lines);
    output.push('\n');

    let mut i = 0;
    // 1行目はタイトル行なのでスキップ
    if !lines.is_empty() {
        i = 1;
    }

    while i < lines.len() {
        let line = &lines[i];

        // コードブロック検出: "code:filename"
        if line.trim_start().starts_with("code:") {
            let code_label = line.trim_start().strip_prefix("code:").unwrap().trim();
            // 言語推定: 拡張子があればそれを使用
            let lang = if let Some(ext) = code_label.rsplit('.').next() {
                match ext {
                    "py" => "python",
                    "js" => "javascript",
                    "ts" => "typescript",
                    "rb" => "ruby",
                    "rs" => "rust",
                    "go" => "go",
                    "sh" => "bash",
                    "sql" => "sql",
                    "html" => "html",
                    "css" => "css",
                    "json" => "json",
                    "yaml" | "yml" => "yaml",
                    "toml" => "toml",
                    "md" => "markdown",
                    "java" => "java",
                    "cpp" | "cc" => "cpp",
                    "c" => "c",
                    "r" | "R" => "r",
                    _ => code_label, // 拡張子が不明ならラベルをそのまま
                }
            } else {
                code_label
            };
            output.push_str(&format!("```{}\n", lang));

            // コードブロック本体: 次の行からインデントが続く限り
            i += 1;
            while i < lines.len() {
                let code_line = &lines[i];
                // Scrapbox のコードブロックはインデントされている
                if code_line.starts_with(' ') || code_line.starts_with('\t') {
                    // 先頭1レベル分のインデントを除去
                    let stripped = if code_line.starts_with('\t') {
                        &code_line[1..]
                    } else if code_line.starts_with(' ') {
                        &code_line[1..]
                    } else {
                        code_line
                    };
                    output.push_str(stripped);
                    output.push('\n');
                    i += 1;
                } else {
                    break;
                }
            }
            output.push_str("```\n");
            continue;
        }

        // Gyazo 画像ダウンロード（DLモード有効時）
        if download_images {
            let gyazo_re = Regex::new(r"https://(?:i\.)?gyazo\.com/([a-f0-9]+)").unwrap();
            for cap in gyazo_re.captures_iter(line) {
                let id = &cap[1];
                let _ = downloader::download_gyazo_image(id, attachments_dir);
            }
        }

        // インライン変換
        let converted = convert_inline(line, download_images);
        // インデント → リスト変換
        let converted = convert_indent(&converted);

        output.push_str(&converted);
        output.push('\n');

        // 平文行の後に空行を挿入（Obsidian で改行を反映させるため）
        // リスト項目・見出し・画像・空行は対象外
        if !converted.is_empty()
            && !converted.starts_with("- ")
            && !converted.trim_start().starts_with("- ")
            && !converted.starts_with("**")
            && !converted.starts_with("![")
            && !converted.starts_with('#')
        {
            output.push('\n');
        }

        i += 1;
    }

    output
}

/// ファイル名として安全な文字列に変換
pub fn sanitize_filename(title: &str) -> String {
    title
        .replace('/', "／")
        .replace('\\', "＼")
        .replace(':', "：")
        .replace('*', "＊")
        .replace('?', "？")
        .replace('"', "＂")
        .replace('<', "＜")
        .replace('>', "＞")
        .replace('|', "｜")
}

// ============================================================
// テスト
// ============================================================
#[cfg(test)]
mod tests {
    use super::*;

    // --- format_date ---
    #[test]
    fn test_format_date() {
        // 2019-09-30 UTC
        assert_eq!(format_date(1569805852), "2019-09-30");
    }

    // --- extract_tags ---
    #[test]
    fn test_extract_tags() {
        let lines = vec![
            "タイトル".to_string(),
            "本文 #ML".to_string(),
            "#用語".to_string(),
            "#ML".to_string(), // 重複
        ];
        let tags = extract_tags(&lines[1..]);
        assert_eq!(tags, vec!["ML", "用語"]);
    }

    #[test]
    fn test_extract_tags_empty() {
        let lines: Vec<String> = vec!["タイトル".to_string()];
        let tags = extract_tags(&lines[1..]);
        assert!(tags.is_empty());
    }

    // --- convert_inline ---
    #[test]
    fn test_icon_conversion() {
        assert_eq!(convert_inline("[user.icon]", true), "user");
        assert_eq!(
            convert_inline("[Scrapboxの使い方.icon]", true),
            "Scrapboxの使い方"
        );
    }

    #[test]
    fn test_bold_conversion() {
        assert_eq!(convert_inline("[* 太字テスト]", true), "**太字テスト**");
        assert_eq!(convert_inline("[** 強調]", true), "**強調**");
    }

    #[test]
    fn test_math_conversion() {
        assert_eq!(convert_inline("[$ x^2 + y^2]", true), "$x^2 + y^2$");
    }

    #[test]
    fn test_gyazo_inline_conversion() {
        assert_eq!(
            convert_inline("[https://gyazo.com/dffc984653a6ebe6370ec9e68a861fb9]", true),
            "![[dffc984653a6ebe6370ec9e68a861fb9.png]]"
        );
    }

    #[test]
    fn test_gyazo_double_bracket() {
        // [[https://gyazo.com/ID]] のパターン
        assert_eq!(
            convert_inline(
                "[[https://gyazo.com/9eeb738acb5827f49109f260b04efb25]]",
                true
            ),
            "![[9eeb738acb5827f49109f260b04efb25.png]]"
        );
    }

    #[test]
    fn test_internal_link_conversion() {
        assert_eq!(
            convert_inline("参照: [[既存リンク]]", true),
            "参照: [[既存リンク]]"
        );
    }

    #[test]
    fn test_tag_removal() {
        assert_eq!(convert_inline("テスト #ML #用語", true), "テスト");
    }

    // --- convert_indent ---
    #[test]
    fn test_indent_to_list() {
        assert_eq!(convert_indent(" 項目1"), "- 項目1");
        assert_eq!(convert_indent("  項目2"), "  - 項目2");
        assert_eq!(convert_indent("   項目3"), "    - 項目3");
    }

    #[test]
    fn test_no_indent() {
        assert_eq!(convert_indent("通常テキスト"), "通常テキスト");
    }

    #[test]
    fn test_empty_line() {
        assert_eq!(convert_indent(""), "");
        assert_eq!(convert_indent("  "), "");
    }

    // --- generate_frontmatter ---
    #[test]
    fn test_frontmatter_generation() {
        let lines = vec![
            "テストページ".to_string(),
            "本文 #タグ1".to_string(),
            "#タグ2".to_string(),
        ];
        let fm = generate_frontmatter("テストページ", 1569805852, 1645293787, &lines);
        assert!(fm.contains("title: \"テストページ\""));
        assert!(fm.contains("  - \"タグ1\""));
        assert!(fm.contains("  - \"タグ2\""));
        assert!(fm.contains("created: 2019-09-30"));
        assert!(fm.contains("updated: 2022-02-19"));
    }

    // --- sanitize_filename ---
    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("path/to:file"), "path／to：file");
        assert_eq!(sanitize_filename("normal"), "normal");
    }

    // --- convert_page (統合テスト) ---
    #[test]
    fn test_convert_page_basic() {
        let lines = vec![
            "テストページ".to_string(),
            "本文テキスト".to_string(),
            "[https://gyazo.com/abc123def456abc123def456abc123de]".to_string(),
            " インデント項目".to_string(),
            "[* 太字テスト]".to_string(),
            "[$ E=mc^2]".to_string(),
            "#タグ".to_string(),
        ];
        let result = convert_page(
            "テストページ",
            1569805852,
            1645293787,
            &lines,
            Path::new("/tmp/attachments"),
            false, // DLしない
        );
        assert!(result.starts_with("---\n"));
        assert!(result.contains("title: \"テストページ\""));
        // 平文行の後に空行が挿入されていることを確認
        assert!(result.contains("本文テキスト\n\n"));
        // ダウンロードしない場合は外部画像リンクが出力される
        assert!(result.contains("![](https://i.gyazo.com/abc123def456abc123def456abc123de.png)"));
        assert!(result.contains("- インデント項目"));
        assert!(result.contains("**太字テスト**"));
        assert!(result.contains("$E=mc^2$"));
    }

    #[test]
    fn test_convert_page_code_block() {
        let lines = vec![
            "コードテスト".to_string(),
            "code:test.py".to_string(),
            " def hello():".to_string(),
            "  print('hello')".to_string(),
            "通常行".to_string(),
        ];
        let result = convert_page(
            "コードテスト",
            0,
            0,
            &lines,
            Path::new("/tmp/attachments"),
            false,
        );
        assert!(result.contains("```python\n"));
        assert!(result.contains("def hello():\n"));
        assert!(result.contains(" print('hello')\n"));
        assert!(result.contains("```\n"));
        // 平文行の後に空行が挿入されていることを確認
        assert!(result.contains("通常行\n\n"));
    }
}
