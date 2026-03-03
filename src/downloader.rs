use std::fs;
use std::path::Path;

/// Gyazo URL から画像をダウンロードして Attachments フォルダに保存する。
/// 既にファイルが存在する場合はスキップ。
/// 成功時にローカルファイル名を返す。
pub fn download_gyazo_image(
    gyazo_id: &str,
    attachments_dir: &Path,
) -> Result<String, Box<dyn std::error::Error>> {
    let filename = format!("{}.png", gyazo_id);
    let filepath = attachments_dir.join(&filename);

    // 冪等性: 既にダウンロード済みならスキップ
    if filepath.exists() {
        return Ok(filename);
    }

    let url = format!("https://i.gyazo.com/{}.png", gyazo_id);

    let response = reqwest::blocking::get(&url)?;

    if !response.status().is_success() {
        return Err(format!("Failed to download {}: status {}", url, response.status()).into());
    }

    let bytes = response.bytes()?;
    fs::write(&filepath, &bytes)?;

    Ok(filename)
}

/// Gyazo URL から ID を抽出する
/// 例: "https://gyazo.com/dffc984653a6ebe6370ec9e68a861fb9" → Some("dffc984653a6ebe6370ec9e68a861fb9")
pub fn extract_gyazo_id(url: &str) -> Option<String> {
    let url = url.trim();
    // https://gyazo.com/ID or https://i.gyazo.com/ID.png
    if let Some(rest) = url.strip_prefix("https://gyazo.com/") {
        let id = rest.trim_end_matches(".png");
        if !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(id.to_string());
        }
    }
    if let Some(rest) = url.strip_prefix("https://i.gyazo.com/") {
        let id = rest.trim_end_matches(".png");
        if !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(id.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_gyazo_id_standard() {
        assert_eq!(
            extract_gyazo_id("https://gyazo.com/dffc984653a6ebe6370ec9e68a861fb9"),
            Some("dffc984653a6ebe6370ec9e68a861fb9".to_string())
        );
    }

    #[test]
    fn test_extract_gyazo_id_i_domain() {
        assert_eq!(
            extract_gyazo_id("https://i.gyazo.com/dffc984653a6ebe6370ec9e68a861fb9.png"),
            Some("dffc984653a6ebe6370ec9e68a861fb9".to_string())
        );
    }

    #[test]
    fn test_extract_gyazo_id_invalid() {
        assert_eq!(extract_gyazo_id("https://example.com/image.png"), None);
        assert_eq!(extract_gyazo_id("not a url"), None);
    }
}
