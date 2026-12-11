//! Stable formatting predicate shared by persisted signer and wallet validation.

pub(crate) fn label_has_unsafe_formatting(label: &str) -> bool {
    label.chars().any(|character| {
        character.is_control()
            || matches!(
                character,
                '\u{00ad}'
                    | '\u{034f}'
                    | '\u{061c}'
                    | '\u{180e}'
                    | '\u{200b}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'..='\u{2069}'
                    | '\u{feff}'
                    | '\u{fff9}'..='\u{fffb}'
            )
    })
}

#[cfg(test)]
mod tests {
    use super::label_has_unsafe_formatting;

    #[test]
    fn rejects_control_directional_and_invisible_legacy_formatting() {
        for character in [
            '\u{0000}', '\u{001f}', '\u{007f}', '\u{00ad}', '\u{034f}', '\u{061c}', '\u{180e}',
            '\u{200b}', '\u{200f}', '\u{202a}', '\u{202e}', '\u{2060}', '\u{2069}', '\u{feff}',
            '\u{fff9}', '\u{fffb}',
        ] {
            assert!(label_has_unsafe_formatting(&format!(
                "valid{character}label"
            )));
        }
    }

    #[test]
    fn preserves_legacy_visible_and_extended_predicate_compatibility() {
        for label in ["Family wallet", "Épargne", "Satoshi₿", "", "legacy\u{0600}"] {
            assert!(!label_has_unsafe_formatting(label));
        }
    }
}
