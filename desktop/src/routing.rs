//! Public routing data. Neither the draft nor a saved session carries an API key.
use crate::{catalog::valid_model, owner::Res};
use eframe::egui::TextBuffer;
use std::{any::TypeId, ops::Range};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Route {
    #[default]
    Manual,
    Codex,
    Alibaba,
    OpenRouter,
    DeepSeek,
    OpenAi,
}
impl Route {
    pub const ALL: [Self; 6] = [
        Self::Manual,
        Self::Alibaba,
        Self::Codex,
        Self::OpenRouter,
        Self::DeepSeek,
        Self::OpenAi,
    ];

    pub fn parse(id: &str) -> Res<Self> {
        Self::ALL
            .into_iter()
            .find(|r| r.id() == id)
            .ok_or_else(|| "Unknown provider in saved session. No route was substituted.".into())
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Codex => "codex",
            Self::Alibaba => "alibaba",
            Self::OpenRouter => "openrouter",
            Self::DeepSeek => "deepseek",
            Self::OpenAi => "openai",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Manual => "Manual handoff",
            Self::Codex => "Codex / ChatGPT",
            Self::Alibaba => "Alibaba Token Plan",
            Self::OpenRouter => "OpenRouter",
            Self::DeepSeek => "DeepSeek",
            Self::OpenAi => "OpenAI",
        }
    }
    pub fn key_name(self) -> Option<&'static str> {
        match self {
            Self::Manual | Self::Codex | Self::Alibaba => None,
            Self::OpenRouter => Some("OPENROUTER_API_KEY"),
            Self::DeepSeek => Some("DEEPSEEK_API_KEY"),
            Self::OpenAi => Some("OPENAI_API_KEY"),
        }
    }
    pub fn destination(self) -> Res<&'static str> {
        match self {
            Self::OpenRouter => Ok("https://openrouter.ai/api/v1/chat/completions"),
            Self::OpenAi => Ok("https://api.openai.com/v1/chat/completions"),
            Self::DeepSeek => Ok("https://api.deepseek.com/chat/completions"),
            _ => Err("Choose a direct provider.".into()),
        }
    }
    pub fn key_present(self) -> bool {
        self.key_name()
            .and_then(std::env::var_os)
            .is_some_and(|v| !v.is_empty())
    }
    pub fn direct(self) -> bool {
        self.key_name().is_some()
    }
    pub fn billing(self) -> &'static str {
        match self {
            Self::Codex => "ChatGPT quota or credits",
            Self::Manual => "Operator   /   No API charge",
            Self::Alibaba => "Interactive   /   Token Plan",
            _ => "Direct API   /   Billed by provider",
        }
    }
    pub fn label(self, model: &str) -> String {
        let title = match self {
            Self::Manual => "Manual",
            Self::Alibaba => "Alibaba",
            _ => self.title(),
        };
        if model.is_empty() {
            format!("{title} / Choose a model")
        } else {
            format!("{title} / {model}")
        }
    }
    pub fn validate(self, model: &str) -> Res<()> {
        if !valid_model(model) {
            return Err(
                "Enter an exact model ID. Never enter a secret, URL or routing alias.".into(),
            );
        }
        let exact = |part: &str| {
            part.as_bytes()
                .last()
                .is_some_and(u8::is_ascii_alphanumeric)
                && !part.contains(['/', ':'])
                && !part.to_ascii_lowercase().split(['.', '-', '_']).any(|w| {
                    matches!(
                        w,
                        "auto"
                            | "router"
                            | "fallback"
                            | "latest"
                            | "preset"
                            | "search"
                            | "online"
                            | "research"
                            | "sonar"
                    )
                })
        };
        if self == Self::Codex
            && !(model.len() <= 48
                && model.starts_with("gpt-")
                && model.as_bytes().get(4).is_some_and(u8::is_ascii_digit)
                && model.split(['.', '-', '_']).all(|part| {
                    !part.is_empty() && part.bytes().all(|v| v.is_ascii_alphanumeric())
                })
                && exact(model))
        {
            return Err("Enter an exact gpt- model available in your signed-in Codex CLI.".into());
        }
        if self == Self::OpenRouter {
            if !model.split_once('/').is_some_and(|(p, m)| {
                !p.eq_ignore_ascii_case("openrouter")
                    && exact(p)
                    && exact(m.strip_suffix(":free").unwrap_or(m))
            }) {
                return Err("Use a specific vendor/model ID, optionally ending in :free.".into());
            }
        } else if self.direct() && !exact(model) {
            return Err(
                "Choose an explicit chat model ID without a routing alias or provider prefix."
                    .into(),
            );
        }
        if self.direct() && model == "operator" {
            return Err("Choose a provider model before creating a direct request.".into());
        }
        Ok(())
    }
}

/// Discard a suspicious paste before it enters the visible edit buffer, undo
/// history, the graph or the saved route. A model name is never a key field.
pub struct ModelInput<'a> {
    pub text: &'a mut String,
    pub refused: bool,
}
impl TextBuffer for ModelInput<'_> {
    fn as_str(&self) -> &str {
        self.text.as_str()
    }
    fn is_mutable(&self) -> bool {
        true
    }
    fn type_id(&self) -> TypeId {
        TypeId::of::<ModelInput<'static>>()
    }
    fn delete_char_range(&mut self, range: Range<usize>) {
        self.text.delete_char_range(range);
    }
    fn insert_text(&mut self, text: &str, index: usize) -> usize {
        if text.len() + self.text.len() <= 160
            && text
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"./:_-".contains(&c))
        {
            let mut next = self.text.clone();
            let count = next.insert_text(text, index);
            if !crate::catalog::looks_sensitive(&next) && !next.contains("://") {
                *self.text = next;
                return count;
            }
        }
        self.refused = true;
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_require_explicit_selection_with_no_substitution() {
        assert!(Route::parse("unknown").is_err());
        for r in Route::ALL {
            assert_eq!(Route::parse(r.id()).unwrap(), r);
            for val in [
                "",
                "auto",
                "openrouter/auto",
                "x:auto",
                "https://host/key",
                "sk-fake",
            ] {
                assert!(r.validate(val).is_err());
            }
        }
        assert!(Route::OpenRouter.validate("vendor/model-name").is_ok());
        assert!(Route::OpenRouter.validate("missing-vendor").is_err());
        assert!(Route::DeepSeek.validate("operator").is_err());
        assert!(!Route::Manual.direct() && !Route::Alibaba.direct());
        assert!(Route::parse("local").is_err());
        assert!(Route::OpenRouter.validate("vendor/model:free").is_ok());
        assert!(Route::OpenAi.validate("gpt-latest").is_err());
    }
    #[test]
    fn provider_field_rejects_credentials_before_render() {
        let mut text = String::new();
        let mut model = ModelInput {
            text: &mut text,
            refused: false,
        };
        for paste in [
            "sk-test-only",
            "Bearer dummy",
            "vendor/sk-or-FAKE",
            "user@host",
            &"0".repeat(64),
        ] {
            assert_eq!(model.insert_text(paste, 0), 0);
            assert!(model.as_str().is_empty());
        }
        assert!(model.refused);
        assert_eq!(model.insert_text("vendor/", 0), 7);
        assert_eq!(model.insert_text("id", 7), 2);
        assert_eq!(model.as_str(), "vendor/id");
    }
}
