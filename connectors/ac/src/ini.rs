//! Les fichiers `.ini` du jeu et des mods, plus permissifs que la norme.

pub struct Ini {
    sections: Vec<(String, Vec<(String, String)>)>,
}

impl Ini {
    pub fn parse(text: &str) -> Self {
        let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for line in text.lines() {
            let line = clean(line);
            if let Some(name) = header(line) {
                sections.push((name.to_string(), Vec::new()));
            } else if let (Some((key, value)), Some((_, keys))) =
                (line.split_once('='), sections.last_mut())
            {
                keys.push((key.trim().to_string(), value.trim().to_string()));
            }
        }
        Ini { sections }
    }

    pub fn sections(&self) -> impl Iterator<Item = &str> {
        self.sections.iter().map(|(name, _)| name.as_str())
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let (_, keys) = self.sections.iter().find(|(name, _)| name == section)?;
        let (_, value) = keys.iter().find(|(k, _)| k == key)?;
        (!value.is_empty()).then_some(value.as_str())
    }

    pub fn number(&self, section: &str, key: &str) -> Option<f64> {
        let value: f64 = self.get(section, key)?.parse().ok()?;
        value.is_finite().then_some(value)
    }
}

/// Retire le commentaire d'une ligne. Certains mods en ouvrent avec `//`.
fn clean(line: &str) -> &str {
    let line = line.split(';').next().unwrap_or_default().trim();
    if line.starts_with('/') {
        ""
    } else {
        line
    }
}

fn header(line: &str) -> Option<&str> {
    Some(line.strip_prefix('[')?.split(']').next()?.trim())
}

/// Remplace la valeur d'une clé sans toucher au reste du fichier. La section
/// est ajoutée si elle manque.
pub fn replace(text: &str, section: &str, key: &str, value: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut inside = false;
    let mut done = false;
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let content = clean(line);
        if let Some(name) = header(content) {
            inside = name == section;
        } else if inside
            && !done
            && content
                .split_once('=')
                .is_some_and(|(k, _)| k.trim() == key)
        {
            lines.push(format!("{key}={value}"));
            done = true;
            continue;
        }
        lines.push(line.to_string());
    }
    if !done {
        lines.extend([
            String::new(),
            format!("[{section}]"),
            format!("{key}={value}"),
        ]);
    }
    lines.push(String::new());
    lines.join(newline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_fichiers_des_mods() {
        let ini = Ini::parse("///////\n;TYRES\n[A] ; note\nMIN = -3.8 ;deg\nVIDE=\n\n[B]\nX=1\n");
        assert_eq!(ini.sections().collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(ini.number("A", "MIN"), Some(-3.8));
        assert_eq!(ini.get("A", "VIDE"), None);
        assert_eq!(ini.get("B", "MIN"), None);
    }

    #[test]
    fn remplace_une_valeur_sans_toucher_au_reste() {
        let text = "\r\n[A]\r\nVALUE=1\r\n[B]\r\nVALUE=2 ; note\r\n";
        assert_eq!(
            replace(text, "A", "VALUE", "9"),
            "\r\n[A]\r\nVALUE=9\r\n[B]\r\nVALUE=2 ; note\r\n"
        );
        assert!(replace(text, "C", "VALUE", "3").ends_with("\r\n[C]\r\nVALUE=3\r\n"));
    }
}
