pub(crate) fn without_markup(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut in_markup = false;
    for character in text.chars() {
        match character {
            '<' => in_markup = true,
            '>' => in_markup = false,
            _ if !in_markup => plain.push(character),
            _ => {}
        }
    }
    plain
}

pub(crate) fn title_name(text: &str) -> String {
    if text.chars().any(char::is_lowercase) {
        return text.to_owned();
    }

    text.split(' ')
        .map(|word| {
            let (lead, letters) = word.split_at(word.find(char::is_alphabetic).unwrap_or(0));
            let mut letters = letters.chars();
            letters.next().map_or_else(
                || word.to_owned(),
                |first| {
                    lead.chars()
                        .chain(first.to_uppercase())
                        .chain(letters.flat_map(char::to_lowercase))
                        .collect()
                },
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn capital_numerals(name: &str) -> String {
    let is_numeral = |word: &str| {
        word.starts_with(['I', 'V', 'X'])
            && word
                .chars()
                .all(|letter| matches!(letter.to_ascii_uppercase(), 'I' | 'V' | 'X'))
    };

    name.split(' ')
        .map(|word| {
            if is_numeral(word) {
                word.to_ascii_uppercase()
            } else {
                word.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_dropped() {
        assert_eq!(
            without_markup("Kill |COUNT| Enemies with <DT_POISON>Toxin Damage."),
            "Kill |COUNT| Enemies with Toxin Damage."
        );
    }

    #[test]
    fn roman_numerals_only() {
        assert_eq!(capital_numerals("Ekwana Ii Jai"), "Ekwana II Jai");
        assert_eq!(
            capital_numerals("Tennovip Xi'An 2026 Glyph"),
            "Tennovip Xi'An 2026 Glyph"
        );
    }

    #[test]
    fn title_case_of_capitals() {
        assert_eq!(title_name("CLEARANCE: AGNESIS"), "Clearance: Agnesis");
        assert_eq!(title_name("2-for-1"), "2-for-1");
        assert_eq!(
            title_name("RISE AND FALL (NARMER)"),
            "Rise And Fall (Narmer)"
        );
    }
}
