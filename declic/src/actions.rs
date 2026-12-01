//! Filtrage des actions rapides (F7).
//!
//! Chaque mot tapé doit être le début d'un mot du nom de l'action, sans tenir compte des
//! majuscules ni des accents : « expl » trouve « Expliquer simplement », « tab csv » trouve
//! « Tableau → CSV ». Une vraie question (« pourquoi ça plante ») ne correspond à aucune
//! action et part donc comme précision.

/// Minuscules sans accents, mots séparés par tout ce qui n'est pas alphanumérique.
fn words(s: &str) -> Vec<String> {
    let folded: String = s
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'œ' => 'o',
            c => c,
        })
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// L'action `name` correspond-elle au texte tapé ? Un texte vide correspond à tout.
pub fn matches(name: &str, query: &str) -> bool {
    // Au-delà d'une ligne ou d'une phrase, c'est une question, pas un filtre.
    if query.contains('\n') || query.chars().count() > 40 {
        return false;
    }
    let name_words = words(name);
    let query_words = words(query);
    query_words.iter().all(|q| name_words.iter().any(|n| n.starts_with(q.as_str())))
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn prefixes_ignore_case_and_accents() {
        assert!(matches("Expliquer simplement", "expl"));
        assert!(matches("Expliquer simplement", "SIMPL"));
        assert!(matches("Résumer", "resum"));
        assert!(matches("Tableau → CSV", "tab csv"));
        assert!(matches("Corriger l'erreur", "erreur"));
        assert!(matches("Répondre", ""));
    }

    #[test]
    fn questions_do_not_match() {
        assert!(!matches("Expliquer simplement", "explique en rust"));
        assert!(!matches("Code → commenter", "pourquoi ce code plante"));
        assert!(!matches("Traduire", "trad\nsuite"));
        assert!(!matches("Résumer", "résumé de ce très long paragraphe qui dépasse la limite"));
    }
}
