//! Keep diagnostics separate from document text. Switching languages can then
//! update an existing queue, including errors, without re-reading any files.
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Ru,
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        match code {
            "ru" => Self::Ru,
            _ => Self::En,
        }
    }

    pub fn code(self) -> &'static str {
        self.pick("en", "ru")
    }

    pub fn pick<T>(self, en: T, ru: T) -> T {
        match self {
            Self::En => en,
            Self::Ru => ru,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    Limits,
    Table,
    Json,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<Topic>,
    pub en: String,
    pub ru: String,
}

impl Message {
    pub fn new(en: impl Into<String>, ru: impl Into<String>) -> Self {
        Self {
            en: en.into(),
            topic: None,
            ru: ru.into(),
        }
    }

    pub fn help(mut self, topic: Topic) -> Self {
        self.topic = Some(topic);
        self
    }

    pub fn for_language(&self, language: Language) -> &str {
        language.pick(&self.en, &self.ru)
    }

    pub fn with_source(self, name: &str) -> Self {
        Self::new(
            format!("{name}: {}", self.en),
            format!("{name}: {}", self.ru),
        )
    }
}
