pub(super) mod bailian;
pub(super) mod gemini;

pub(super) enum Credentials {
    Gemini(String),
    Bailian { key: String, base_url: String },
}
