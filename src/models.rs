use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ScrapboxExport {
    #[serde(rename = "displayName")]
    pub display_name: String,
    pub exported: i64,
    #[serde(default)]
    pub pages: Vec<Page>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct Page {
    pub title: String,
    pub created: i64,
    pub updated: i64,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub lines: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserialize_minimal() {
        let json = r#"{
            "displayName": "Test Project",
            "exported": 1772008179,
            "pages": [{
                "title": "Test Page",
                "created": 1569805852,
                "updated": 1645293787,
                "id": "abc123",
                "lines": ["Test Page", "Hello world"]
            }]
        }"#;
        let export: ScrapboxExport = serde_json::from_str(json).unwrap();
        assert_eq!(export.pages.len(), 1);
        assert_eq!(export.pages[0].title, "Test Page");
        assert_eq!(export.pages[0].lines.len(), 2);
    }

    #[test]
    fn test_deserialize_with_missing_fields() {
        let json = r#"{
            "displayName": "Test",
            "exported": 0,
            "pages": [{
                "title": "Minimal",
                "created": 0,
                "updated": 0
            }]
        }"#;
        let export: ScrapboxExport = serde_json::from_str(json).unwrap();
        assert_eq!(export.pages[0].lines.len(), 0);
        assert_eq!(export.pages[0].id, "");
    }
}
