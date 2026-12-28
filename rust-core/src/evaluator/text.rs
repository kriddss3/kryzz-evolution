//! Closed string transformations. Separators are data, never format strings.
use super::{identifier, pattern, UNSUPPORTED};
use anyhow::{ensure, Result};
use std::fmt;
use unicode_casefold::UnicodeCaseFold;

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Preserve,
    Lower,
    Fold,
}

#[derive(Clone, Copy)]
enum Spaces<'a> {
    Preserve,
    Replace(&'a str),
    Join(&'a str),
}

pub(super) struct Label<'a> {
    pub receiver: &'a str,
    trim: bool,
    case: Case,
    spaces: Spaces<'a>,
}

fn separator(literal: &str) -> Result<&str> {
    let text = literal
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .or_else(|| literal.strip_prefix('"').and_then(|s| s.strip_suffix('"')));
    text.filter(|s| pattern!(r"^[a-zA-Z0-9_ .:/-]{0,8}$").is_match(s))
        .ok_or_else(|| anyhow::anyhow!(UNSUPPORTED))
}

impl<'a> Label<'a> {
    pub fn parse(expr: &'a str) -> Result<Self> {
        let (base, spaces) = if let Some((sep, inner)) = expr.split_once(".join(") {
            let base = inner
                .strip_suffix(".split())")
                .ok_or_else(|| anyhow::anyhow!(UNSUPPORTED))?;
            (base, Spaces::Join(separator(sep)?))
        } else if let Some((base, args)) = expr.split_once(".replace(") {
            let (from, to) = args
                .strip_suffix(')')
                .and_then(|s| s.split_once(','))
                .ok_or_else(|| anyhow::anyhow!(UNSUPPORTED))?;
            ensure!(separator(from.trim())? == " ", UNSUPPORTED);
            (base, Spaces::Replace(separator(to.trim())?))
        } else {
            (expr, Spaces::Preserve)
        };
        let (base, case) = if let Some(s) = base.strip_suffix(".lower()") {
            (s, Case::Lower)
        } else if let Some(s) = base.strip_suffix(".casefold()") {
            (s, Case::Fold)
        } else {
            (base, Case::Preserve)
        };
        let trim = base.ends_with(".strip()");
        let receiver = base.strip_suffix(".strip()").unwrap_or(base);
        identifier(receiver)?;
        Ok(Self {
            receiver,
            trim,
            case,
            spaces,
        })
    }

    pub fn add_fixture_trim(&mut self) -> bool {
        let changed = self.case == Case::Lower && !self.trim;
        self.trim |= changed;
        changed
    }

    pub fn rewrite(&mut self, tactic: &str) {
        match tactic {
            "casefold" if self.case == Case::Lower => self.case = Case::Fold,
            "whitespace" | "compact" => {
                if let Spaces::Replace(sep) = self.spaces {
                    self.spaces = Spaces::Join(if tactic == "compact" { "" } else { sep });
                }
            }
            _ => {}
        }
    }

    pub fn transform(&self, input: &str) -> Result<String> {
        let word = if self.trim { input.trim() } else { input };
        let word = match self.case {
            Case::Preserve => word.to_owned(),
            Case::Lower => word.to_lowercase(),
            Case::Fold => word.case_fold().collect(),
        };
        ensure!(word.len() <= 4096, "Text result is too large.");
        let result = match self.spaces {
            Spaces::Preserve => word,
            Spaces::Replace(sep) => {
                ensure!(
                    (word.len() + 1) * (sep.len() + 1) <= 32768,
                    "Replacement too large."
                );
                word.replace(' ', sep)
            }
            Spaces::Join(sep) => {
                let words: Vec<_> = word.split_whitespace().collect();
                ensure!(words.len() <= 256, "Too many words.");
                words.join(sep)
            }
        };
        ensure!(result.len() <= 4096, "Text result is too large.");
        Ok(result)
    }
}

impl fmt::Display for Label<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Spaces::Join(sep) = self.spaces {
            write!(f, "'{sep}'.join(")?;
        }
        f.write_str(self.receiver)?;
        if self.trim {
            f.write_str(".strip()")?;
        }
        f.write_str(match self.case {
            Case::Preserve => "",
            Case::Lower => ".lower()",
            Case::Fold => ".casefold()",
        })?;
        match self.spaces {
            Spaces::Preserve => Ok(()),
            Spaces::Replace(sep) => write!(f, ".replace(' ', '{sep}')"),
            Spaces::Join(_) => f.write_str(".split())"),
        }
    }
}
