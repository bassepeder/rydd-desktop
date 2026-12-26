// the languages Rydd is translated into
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    English,
    Norwegian,
}

impl Language {
    // anything Rydd isn't translated into gets English
    pub fn from_locale(locale: &str) -> Language {
        let language = locale.split(['-', '_']).next().unwrap_or("").to_lowercase();
        match language.as_str() {
            "nb" | "nn" | "no" => Language::Norwegian,
            _ => Language::English,
        }
    }

    // the web view picks its strings by this
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Norwegian => "nb",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norwegian_in_all_its_spellings() {
        assert_eq!(Language::from_locale("nb-NO"), Language::Norwegian);
        assert_eq!(Language::from_locale("nn_NO"), Language::Norwegian);
        assert_eq!(Language::from_locale("NO"), Language::Norwegian);
    }

    #[test]
    fn everything_else_is_english() {
        assert_eq!(Language::from_locale("en-NO"), Language::English);
        assert_eq!(Language::from_locale("de-DE"), Language::English);
        assert_eq!(Language::from_locale(""), Language::English);
    }
}
