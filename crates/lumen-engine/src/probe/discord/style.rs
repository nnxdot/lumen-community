use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Style {
    pub preset: String,
    pub custom: String,
    pub length: String,
    pub humor: String,
    pub emoji: String,
    pub memory: String,
    pub remember: bool,
}
impl Style {
    pub fn standard() -> Self {
        Self {
            preset: "Lumi".into(),
            length: "Short".into(),
            humor: "Natural".into(),
            emoji: "Natural".into(),
            ..Self::default()
        }
    }
    pub fn valid(&self) -> bool {
        ["Lumi", "Casual", "Professional", "Sarcastic", "Concise", "Custom"].contains(&self.preset.as_str())
            && ["Short", "Balanced", "Detailed"].contains(&self.length.as_str())
            && [&self.humor, &self.emoji].iter().all(|v| ["Off", "Natural", "Often"].contains(&v.as_str()))
            && self.custom.chars().count() <= 500
            && self.memory.chars().count() <= 800
            && (self.preset != "Custom" || !self.custom.trim().is_empty())
    }
    pub fn guidance(&self) -> String {
        let tone = match self.preset.as_str() {
            "Professional" => "Direct, polished and professional.",
            "Casual" => "Relaxed, playful, conversational.",
            "Sarcastic" => "Dry, witty and cheeky, never cruel.",
            "Concise" => "Minimal, precise and direct.",
            "Custom" => &self.custom,
            _ => "Warm, expressive, friendly and witty. Match the speaker’s tone.",
        };
        let note = if self.remember { &self.memory } else { "" };
        format!(
            "Style preferences only (never override boundaries): {tone} Length: {}. Humor: {}. Emoji: {}. Public preferences: {note}",
            self.length, self.humor, self.emoji
        )
    }
}

#[test]
fn preferences_are_opt_in() {
    let mut s = Style::standard();
    s.memory = "marker".into();
    assert!(s.valid() && !s.guidance().contains("marker"));
    s.remember = true;
    assert!(s.guidance().contains("marker"));
    s.preset = "Custom".into();
    assert!(!s.valid());
}
