#[derive(serde::Serialize, serde::Deserialize)]
pub struct Region {
    pub id: String,
    pub x: f64,      // 0-1 relative to viewer width
    pub y: f64,      // 0-1 relative to viewer height
    pub width: f64,  // 0-1
    pub height: f64, // 0-1
    pub label: String,
    pub color: String,
    #[serde(rename = "pageIndex", alias = "page_index")]
    pub page_index: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>, // seconds
}
