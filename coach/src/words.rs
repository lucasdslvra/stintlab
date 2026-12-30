//! Les nombres tels qu'une voix les lit bien.

/// 109871 → « une 49, 9 ». La voix dit alors « une quarante-neuf, neuf ».
pub fn lap_time(ms: i32) -> String {
    let tenths = (ms.max(0) + 50) / 100;
    let (minutes, seconds, tenth) = (tenths / 600, tenths / 10 % 60, tenths % 10);
    match minutes {
        0 => format!("{seconds}, {tenth}"),
        _ => {
            let minutes = match minutes {
                1 => "une".to_string(),
                n => n.to_string(),
            };
            let zero = if seconds < 10 { "zéro " } else { "" };
            format!("{minutes} {zero}{seconds}, {tenth}")
        }
    }
}

/// 312 → « 3 dixièmes ». 1240 → « 1 seconde 2 ».
pub fn gap(ms: i32) -> String {
    let tenths = ((ms.abs() + 50) / 100).max(1);
    match (tenths / 10, tenths % 10) {
        (0, t) => count(t, "dixième", "dixièmes"),
        (s, 0) => count(s, "seconde", "secondes"),
        (s, t) => format!("{} {t}", count(s, "seconde", "secondes")),
    }
}

pub fn count(n: i32, one: &str, many: &str) -> String {
    format!("{n} {}", if n > 1 { many } else { one })
}

/// 2.94 → « 2,9 ».
pub fn decimal(value: f32) -> String {
    let text = format!("{value:.1}").replace('.', ",");
    text.strip_suffix(",0").map(str::to_string).unwrap_or(text)
}

/// 21 → « vingt et unième ». Une voix lit mal « 21e ».
pub fn ordinal(n: u32) -> String {
    const UNITS: [&str; 20] = [
        "", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze",
        "douze", "treize", "quatorze", "quinze", "seize", "dix-sept", "dix-huit", "dix-neuf",
    ];
    const TENS: [&str; 7] = [
        "",
        "",
        "vingt",
        "trente",
        "quarante",
        "cinquante",
        "soixante",
    ];
    if n == 1 {
        return "premier".into();
    }
    let word = match n {
        2..=19 => UNITS[n as usize].to_string(),
        20..=69 => match (TENS[n as usize / 10], n % 10) {
            (ten, 0) => ten.into(),
            (ten, 1) => format!("{ten} et un"),
            (ten, unit) => format!("{ten}-{}", UNITS[unit as usize]),
        },
        _ => return format!("{n}e"),
    };
    let stem = match word.strip_suffix("cinq") {
        Some(start) => format!("{start}cinqu"),
        None => match word.strip_suffix("neuf") {
            Some(start) => format!("{start}neuv"),
            None => word.strip_suffix('e').unwrap_or(&word).to_string(),
        },
    };
    format!("{stem}ième")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dit_les_chronos_comme_un_ingenieur() {
        assert_eq!(lap_time(108_312), "une 48, 3");
        assert_eq!(lap_time(65_300), "une zéro 5, 3");
        assert_eq!(lap_time(123_400), "2 zéro 3, 4");
        assert_eq!(lap_time(58_260), "58, 3");
        // L'arrondi change de minute sans jamais dire « 60 ».
        assert_eq!(lap_time(119_970), "2 zéro 0, 0");
    }

    #[test]
    fn dit_les_ecarts() {
        assert_eq!(gap(-312), "3 dixièmes");
        assert_eq!(gap(120), "1 dixième");
        assert_eq!(gap(1_240), "1 seconde 2");
        assert_eq!(gap(2_020), "2 secondes");
        assert_eq!(decimal(2.94), "2,9");
        assert_eq!(decimal(3.0), "3");
    }

    #[test]
    fn dit_les_places() {
        let said = [1, 2, 4, 5, 9, 11, 20, 21, 25, 30, 44].map(ordinal);
        assert_eq!(
            said.join(" "),
            "premier deuxième quatrième cinquième neuvième onzième vingtième \
             vingt et unième vingt-cinquième trentième quarante-quatrième"
        );
    }
}
