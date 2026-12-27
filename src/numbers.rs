//! Turns spoken times, versions and numbers into digits. Numbers below ten
//! stay words, as in "two apps", and so does anything unclear, such as
//! "ten fifteen minutes".

use crate::text::words;

const UNITS: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const ORDINALS: [&str; 9] = [
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
];
const LARGE: [&str; 5] = ["hundred", "thousand", "million", "billion", "trillion"];
/// A number below ten is written in digits before these.
const MEASURES: [&str; 6] = [
    "percent", "dollars", "degrees", "million", "billion", "trillion",
];
/// "At nine thirty" is a time. Without one of these or "p.m." it may not be.
const BEFORE_TIME: [&str; 6] = ["at", "by", "until", "till", "before", "after"];
/// "Twenty thirty minutes" is not the year 2030.
const COUNTED: [&str; 9] = [
    "seconds", "minutes", "hours", "days", "weeks", "people", "times", "percent", "dollars",
];

struct Spoken<'a> {
    text: &'a str,
    spans: Vec<(usize, usize)>,
    words: Vec<String>,
}

pub fn digits(text: &str) -> String {
    let spans = words(text);
    let words = spans
        .iter()
        .map(|&(from, to)| text[from..to].to_lowercase())
        .collect();
    let spoken = Spoken { text, spans, words };
    let mut result = String::with_capacity(text.len());
    let mut copied = 0;
    let mut converted = 0;
    let mut ix = 0;
    while ix < spoken.words.len() {
        if spoken.small(ix).is_none() {
            ix += 1;
        } else if let Some((written, count)) = spoken.number(ix, converted) {
            result.push_str(&text[copied..spoken.spans[ix].0]);
            result.push_str(&written);
            copied = spoken.spans[ix + count - 1].1;
            ix += count;
            converted = ix;
        } else {
            // Leave the whole run, not half of it.
            ix += 1;
            while spoken.continues(ix) {
                ix += 1;
            }
        }
    }
    result.push_str(&text[copied..]);
    result
}

/// Each reader returns what it found and how many words it took.
impl Spoken<'_> {
    /// The word at `ix`, when only a space or hyphen separates it from the
    /// one before.
    fn next(&self, ix: usize) -> Option<&str> {
        let word = self.words.get(ix)?;
        let gap = &self.text[self.spans[ix.checked_sub(1)?].1..self.spans[ix].0];
        matches!(gap, " " | "-").then_some(word)
    }

    fn next_in(&self, ix: usize, list: &[&str]) -> bool {
        self.next(ix).is_some_and(|word| list.contains(&word))
    }

    fn digit(&self, ix: usize) -> Option<usize> {
        let word = self.words.get(ix)?;
        UNITS[..10].iter().position(|unit| unit == word)
    }

    /// Below 100.
    fn small(&self, ix: usize) -> Option<(usize, usize)> {
        let word = self.words.get(ix)?;
        if let Some(value) = UNITS.iter().position(|unit| unit == word) {
            return Some((value, 1));
        }
        let tens = (TENS.iter().position(|tens| tens == word)? + 2) * 10;
        match self.next(ix + 1).and_then(|_| self.digit(ix + 1)) {
            Some(unit) if unit > 0 => Some((tens + unit, 2)),
            _ => Some((tens, 1)),
        }
    }

    /// The part after "hundred" or "thousand", with or without "and".
    fn rest(
        &self,
        ix: usize,
        read: impl Fn(usize) -> Option<(usize, usize)>,
    ) -> Option<(usize, usize)> {
        self.next(ix)?;
        let and = usize::from(self.words[ix] == "and");
        self.next(ix + and)?;
        let (value, count) = read(ix + and)?;
        // "Between one hundred and two hundred" is two numbers.
        let separate = self.next_in(ix + and + count, &["hundred"]);
        (value > 0 && !separate).then_some((value, and + count))
    }

    fn below_thousand(&self, ix: usize) -> Option<(usize, usize)> {
        let (value, count) = self.small(ix)?;
        if value == 0 || !self.next_in(ix + count, &["hundred"]) {
            return Some((value, count));
        }
        let (more, extra) = self
            .rest(ix + count + 1, |ix| self.small(ix))
            .unwrap_or_default();
        Some((value * 100 + more, count + 1 + extra))
    }

    fn cardinal(&self, ix: usize) -> Option<(usize, usize)> {
        let (value, count) = self.below_thousand(ix)?;
        if value == 0 || !self.next_in(ix + count, &["thousand"]) {
            return Some((value, count));
        }
        let (more, extra) = self
            .rest(ix + count + 1, |ix| {
                self.below_thousand(ix)
                    .filter(|(_, count)| !self.next_in(ix + count, &["thousand"]))
            })
            .unwrap_or_default();
        Some((value * 1000 + more, count + 1 + extra))
    }

    /// Single digits in a row, where "oh" is zero.
    fn digit_run(&self, ix: usize) -> (String, usize) {
        let mut run = String::new();
        while ix + run.len() < self.words.len() {
            let at = ix + run.len();
            if !run.is_empty() && self.next(at).is_none() {
                break;
            }
            match self.digit(at) {
                Some(digit) => run.push_str(&digit.to_string()),
                None if self.words[at] == "oh" => run.push('0'),
                None => break,
            }
        }
        let count = run.len();
        (run, count)
    }

    /// Whether the word at `ix` carries on the number before it.
    fn continues(&self, ix: usize) -> bool {
        let Some(word) = self.next(ix) else {
            return false;
        };
        let number_follows = self.next(ix + 1).is_some() && self.small(ix + 1).is_some();
        self.small(ix).is_some()
            || LARGE.contains(&word)
            || ORDINALS.contains(&word)
            || (matches!(word, "point" | "oh") && number_follows)
    }

    /// Words before `converted` are already digits.
    fn number(&self, ix: usize, converted: usize) -> Option<(String, usize)> {
        // "A hundred and ten" starts with a word that is not a number.
        let and = ix > 0 && self.words[ix - 1] == "and";
        let large = ix.checked_sub(1 + usize::from(and));
        if self.next(ix).is_some()
            && large.is_some_and(|at| at >= converted && LARGE.contains(&self.words[at].as_str()))
        {
            return None;
        }
        let before = self.next(ix).map_or("", |_| self.words[ix - 1].as_str());
        if let Some(time) = self.time(ix, BEFORE_TIME.contains(&before)) {
            return Some(time);
        }
        if let Some(found) = self.points(ix, before) {
            return Some(found);
        }
        let (run, count) = self.digit_run(ix);
        if count >= 4 && !self.continues(ix + count) {
            return Some((run, count));
        }
        if let Some(year) = self.year(ix) {
            return Some(year);
        }
        let (value, count) = self.cardinal(ix)?;
        let end = ix + count;
        let measured = self.next_in(end, &MEASURES);
        let large = usize::from(measured && self.next_in(end, &LARGE));
        if self.continues(end + large) || (value < 10 && !measured) {
            return None;
        }
        Some((grouped(value), count))
    }

    /// "Eleven twenty two p.m.", "at nine thirty", "three o'clock".
    fn time(&self, ix: usize, expected: bool) -> Option<(String, usize)> {
        let hour = self
            .small(ix)
            .filter(|(hour, _)| (1..=12).contains(hour))?
            .0;
        let half_of_day = |count: usize| {
            let after = self.text[self.spans[ix + count - 1].1..].trim_start_matches(' ');
            ["a.m", "p.m", "A.M", "P.M"]
                .iter()
                .any(|half| after.starts_with(half))
                || self
                    .next(ix + count)
                    .is_some_and(|word| word == "pm" || (word == "am" && after.starts_with("AM")))
        };
        if half_of_day(1) || self.next_in(ix + 1, &["o'clock", "o’clock"]) {
            return Some((hour.to_string(), 1));
        }
        let (minute, count) = self.sixtieth(ix + 1)?;
        let count = count + 1;
        if half_of_day(count) || (expected && !self.continues(ix + count)) {
            return Some((format!("{hour}:{minute:02}"), count));
        }
        let (second, more) = self.sixtieth(ix + count)?;
        half_of_day(count + more).then(|| (format!("{hour}:{minute:02}:{second:02}"), count + more))
    }

    /// Minutes or seconds: "oh four", "fifteen", "twenty two".
    fn sixtieth(&self, ix: usize) -> Option<(usize, usize)> {
        if self.next(ix)? == "oh" {
            self.next(ix + 1)?;
            return Some((self.digit(ix + 1)?, 2));
        }
        self.small(ix).filter(|(value, _)| (10..60).contains(value))
    }

    /// "Two point one point oh", "three point one four".
    fn points(&self, ix: usize, before: &str) -> Option<(String, usize)> {
        let (first, mut count) = self.below_thousand(ix)?;
        let mut written = first.to_string();
        let mut points = 0;
        while self.next_in(ix + count, &["point"]) && self.next(ix + count + 1).is_some() {
            let at = ix + count + 1;
            let (part, more) = match self.digit_run(at) {
                (_, 0) => match self.small(at) {
                    Some((value, more)) => (value.to_string(), more),
                    None => break,
                },
                run => run,
            };
            written = format!("{written}.{part}");
            count += 1 + more;
            points += 1;
        }
        // "At one point two people left."
        let phrase = first == 1 && matches!(before, "at" | "that" | "this" | "some" | "any");
        let large = usize::from(self.next_in(ix + count, &LARGE[1..]));
        let unclear = (points == 1 && phrase) || self.continues(ix + count + large);
        (points > 0 && !unclear).then_some((written, count))
    }

    /// "Nineteen eighty four", "twenty twenty six".
    fn year(&self, ix: usize) -> Option<(String, usize)> {
        let (century, 1) = self.small(ix)? else {
            return None;
        };
        self.next(ix + 1)?;
        let (year, count) = self.small(ix + 1)?;
        let end = ix + 1 + count;
        let clear = !self.continues(end) && !self.next_in(end, &COUNTED);
        (matches!(century, 19 | 20) && year >= 10 && clear)
            .then(|| (format!("{century}{year}"), count + 1))
    }
}

/// Commas from 10,000 up, so that "two thousand twenty six" can be a year.
fn grouped(value: usize) -> String {
    if value < 10_000 {
        value.to_string()
    } else {
        format!("{},{:03}", value / 1000, value % 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::digits;

    #[test]
    fn numbers_become_digits() {
        for (spoken, written) in [
            // Times
            (
                "At eleven twenty two oh four p.m., exactly",
                "At 11:22:04 p.m., exactly",
            ),
            ("Call me at nine thirty.", "Call me at 9:30."),
            ("Eleven oh five PM works", "11:05 PM works"),
            ("three p.m. or four o'clock", "3 p.m. or 4 o'clock"),
            ("done by twelve forty-five", "done by 12:45"),
            // Versions and decimals
            ("saved by two point one point oh.", "saved by 2.1.0."),
            ("Version one point twelve point three", "Version 1.12.3"),
            ("pi is three point one four", "pi is 3.14"),
            ("zero point five percent", "0.5 percent"),
            ("two point five million people", "2.5 million people"),
            // Numbers
            (
                "Twenty-two files and ten-minute breaks",
                "22 files and 10-minute breaks",
            ),
            ("one hundred and five", "105"),
            ("fifteen hundred", "1500"),
            ("twelve thousand five hundred", "12,500"),
            ("one hundred two thousand", "102,000"),
            ("between one hundred and two hundred", "between 100 and 200"),
            ("between ten and twenty", "between 10 and 20"),
            ("five percent, two million", "5 percent, 2 million"),
            // Years and long runs of digits
            ("in twenty twenty six", "in 2026"),
            ("since nineteen eighty-four", "since 1984"),
            ("two thousand twenty six", "2026"),
            ("five oh three five five five one two one two", "5035551212"),
        ] {
            assert_eq!(digits(spoken), written);
        }
    }

    #[test]
    fn small_and_unclear_numbers_stay_words() {
        for text in [
            "that makes two real dictations in a row",
            "One thing: four apps, one by one",
            "No one knows. Oh, I want to go",
            "At one point two people left",
            "the two point guards",
            "I have one point. Two people agree.",
            "ten fifteen minutes",
            "twenty thirty minutes",
            "twenty four seven",
            "fifty fifty",
            "the twenty first of May",
            "a hundred and ten",
            "one, two, three, four",
            "all three am I right",
            "area code five oh three",
            "two million five hundred thousand",
            "Often, tents and someone weigh a ton",
            "Café 2.1.0 at 11:22",
            "",
        ] {
            assert_eq!(digits(text), text);
        }
    }
}
