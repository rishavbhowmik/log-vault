//! Logseq's journal titles. Logseq names journal pages with a date format
//! chosen in its settings (`Dec 6th, 2026`, `06-12-2026`, …), and an export
//! doesn't say which. This finds it.

use chrono::{Datelike, NaiveDate};

/// Every format Logseq offers, in the order Logseq tries them
/// (see docs/vendor/logseq-journal-formats.md).
const FORMATS: [&str; 27] = [
    "do MMM yyyy",
    "do MMMM yyyy",
    "MMM do, yyyy",
    "MMMM do, yyyy",
    "E, dd-MM-yyyy",
    "E, dd.MM.yyyy",
    "E, MM/dd/yyyy",
    "E, yyyy/MM/dd",
    "EEE, dd-MM-yyyy",
    "EEE, dd.MM.yyyy",
    "EEE, MM/dd/yyyy",
    "EEE, yyyy/MM/dd",
    "EEEE, dd-MM-yyyy",
    "EEEE, dd.MM.yyyy",
    "EEEE, MM/dd/yyyy",
    "EEEE, yyyy/MM/dd",
    "dd-MM-yyyy",
    "MM/dd/yyyy",
    "MM-dd-yyyy",
    "MM_dd_yyyy",
    "yyyy/MM/dd",
    "yyyy-MM-dd",
    "yyyy-MM-dd EEE",
    "yyyy-MM-dd EEEE",
    "yyyy_MM_dd",
    "yyyyMMdd",
    "yyyy年MM月dd日",
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    /// `yyyy`
    Year,
    /// `MM`
    Month,
    /// `dd`
    Day,
    /// `do`: `1st`, `2nd`, `23rd`
    Ordinal,
    /// `MMM` (short) or `MMMM`
    MonthName {
        short: bool,
    },
    /// `E`, `EEE` (short) or `EEEE`
    DayName {
        short: bool,
    },
    Text(char),
}

/// One journal title format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format(Vec<Token>);

impl Format {
    fn new(pattern: &str) -> Self {
        const WORDS: [(&str, Token); 9] = [
            ("yyyy", Token::Year),
            ("MMMM", Token::MonthName { short: false }),
            ("MMM", Token::MonthName { short: true }),
            ("MM", Token::Month),
            ("dd", Token::Day),
            ("do", Token::Ordinal),
            ("EEEE", Token::DayName { short: false }),
            ("EEE", Token::DayName { short: true }),
            ("E", Token::DayName { short: true }),
        ];
        let mut tokens = Vec::new();
        let mut rest = pattern;
        while let Some(c) = rest.chars().next() {
            if let Some((word, token)) = WORDS.iter().find(|(word, _)| rest.starts_with(word)) {
                tokens.push(*token);
                rest = &rest[word.len()..];
            } else {
                tokens.push(Token::Text(c));
                rest = &rest[c.len_utf8()..];
            }
        }
        Self(tokens)
    }

    /// The date `name` stands for in this format. The name must be exactly
    /// what this format prints for that date (in any letter case), so
    /// `Mon, 06-12-2026` is rejected when that day was a Sunday.
    pub fn parse(&self, name: &str) -> Option<NaiveDate> {
        let lower = name.to_lowercase();
        let mut rest = lower.as_str();
        let (mut year, mut month, mut day) = (None, None, None);
        for token in &self.0 {
            match token {
                Token::Year => year = Some(digits(&mut rest, 4, 4)?),
                Token::Month => month = Some(digits(&mut rest, 2, 2)?),
                Token::Day => day = Some(digits(&mut rest, 2, 2)?),
                Token::Ordinal => {
                    day = Some(digits(&mut rest, 1, 2)?);
                    letters(&mut rest);
                }
                Token::MonthName { .. } => {
                    let word = letters(&mut rest);
                    let found = MONTHS.iter().position(|m| {
                        let m = m.to_lowercase();
                        m == word || m[..3] == *word
                    })?;
                    month = u32::try_from(found + 1).ok();
                }
                Token::DayName { .. } => {
                    letters(&mut rest);
                }
                Token::Text(c) => rest = rest.strip_prefix(c.to_lowercase().next()?)?,
            }
        }
        let date = NaiveDate::from_ymd_opt(i32::try_from(year?).ok()?, month?, day?)?;
        (rest.is_empty() && self.print(date).to_lowercase() == lower).then_some(date)
    }

    fn print(&self, date: NaiveDate) -> String {
        let month = MONTHS[date.month0() as usize];
        let weekday = DAYS[date.weekday().num_days_from_monday() as usize];
        let piece = |token: &Token| match token {
            Token::Year => format!("{:04}", date.year()),
            Token::Month => format!("{:02}", date.month()),
            Token::Day => format!("{:02}", date.day()),
            Token::Ordinal => {
                let day = date.day();
                let suffix = match (day % 10, day % 100) {
                    (_, 11..=13) => "th",
                    (1, _) => "st",
                    (2, _) => "nd",
                    (3, _) => "rd",
                    _ => "th",
                };
                format!("{day}{suffix}")
            }
            Token::MonthName { short: true } => month[..3].to_string(),
            Token::MonthName { short: false } => month.to_string(),
            Token::DayName { short: true } => weekday[..3].to_string(),
            Token::DayName { short: false } => weekday.to_string(),
            Token::Text(c) => c.to_string(),
        };
        self.0.iter().map(piece).collect()
    }
}

/// Takes `min..=max` leading digits off `rest`.
fn digits(rest: &mut &str, min: usize, max: usize) -> Option<u32> {
    let len = rest
        .bytes()
        .take(max)
        .take_while(u8::is_ascii_digit)
        .count();
    if len < min {
        return None;
    }
    let (number, after) = rest.split_at(len);
    *rest = after;
    number.parse().ok()
}

/// Takes the leading ASCII letters off `rest`.
fn letters<'a>(rest: &mut &'a str) -> &'a str {
    let len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let (word, after) = rest.split_at(len);
    *rest = after;
    word
}

/// The one format that the most `names` are written in, if any is. A tie
/// goes to the format Logseq tries first. One format per export, so
/// `03-04-2026` can't be March 4 on one page and April 3 on another.
pub fn journal_format(names: &[String]) -> Option<Format> {
    let mut best: Option<(usize, Format)> = None;
    for pattern in FORMATS {
        let format = Format::new(pattern);
        let matches = names.iter().filter(|n| format.parse(n).is_some()).count();
        if matches > best.as_ref().map_or(0, |(most, _)| *most) {
            best = Some((matches, format));
        }
    }
    best.map(|(_, format)| format)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(pattern: &str, name: &str) -> Option<String> {
        Format::new(pattern).parse(name).map(|d| d.to_string())
    }

    #[test]
    fn every_format_reads_what_it_prints() {
        // Includes the ordinals 1st 2nd 3rd 4th 11th 12th 13th 21st 22nd 23rd 31st.
        for day in [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 31] {
            let date = NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
            for pattern in FORMATS {
                let format = Format::new(pattern);
                assert_eq!(format.parse(&format.print(date)), Some(date), "{pattern}");
            }
        }
    }

    #[test]
    fn reads_logseq_titles() {
        let iso = Some("2026-12-06".to_string());
        assert_eq!(date("MMM do, yyyy", "Dec 6th, 2026"), iso);
        assert_eq!(date("MMM do, yyyy", "dec 6th, 2026"), iso);
        assert_eq!(date("MMMM do, yyyy", "December 6th, 2026"), iso);
        assert_eq!(date("do MMM yyyy", "6th Dec 2026"), iso);
        assert_eq!(date("EEEE, dd.MM.yyyy", "Sunday, 06.12.2026"), iso);
        assert_eq!(date("yyyy-MM-dd EEE", "2026-12-06 Sun"), iso);
        assert_eq!(date("yyyy年MM月dd日", "2026年12月06日"), iso);
        assert_eq!(date("yyyyMMdd", "20261206"), iso);
    }

    #[test]
    fn rejects_what_logseq_would_not_have_written() {
        assert_eq!(date("MMM do, yyyy", "Dec 6th"), None); // no year
        assert_eq!(date("MMM do, yyyy", "Dec 6, 2026"), None); // no ordinal
        assert_eq!(date("MMM do, yyyy", "Dec 6nd, 2026"), None); // wrong ordinal
        assert_eq!(date("MMM do, yyyy", "December 6th, 2026"), None); // long month
        assert_eq!(date("MMM do, yyyy", "Dec 6th, 2026 notes"), None); // more text
        assert_eq!(date("E, dd-MM-yyyy", "Mon, 06-12-2026"), None); // it was a Sunday
        assert_eq!(date("dd-MM-yyyy", "31-02-2026"), None); // not a real day
        assert_eq!(date("dd-MM-yyyy", "6-12-2026"), None); // one digit
    }

    #[test]
    fn picks_the_format_most_names_use() {
        let pick = |names: &[&str]| {
            journal_format(&names.iter().map(ToString::to_string).collect::<Vec<_>>())
        };
        // 13 can't be a month, so both are day-month-year.
        assert_eq!(
            pick(&["03-04-2026", "13-04-2026"]),
            Some(Format::new("dd-MM-yyyy"))
        );
        assert_eq!(
            pick(&["03-04-2026", "04-13-2026"]),
            Some(Format::new("MM-dd-yyyy"))
        );
        // Ambiguous: Logseq's own order decides.
        assert_eq!(pick(&["03-04-2026"]), Some(Format::new("dd-MM-yyyy")));
        assert_eq!(pick(&["Rust", "Dec 6th"]), None);
    }
}
