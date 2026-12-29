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
}
