//! Text changes that need no model: corrections and the Light level.

use crate::numbers;

/// Ranges of the words in `text`. Apostrophes stay inside a word.
pub fn words(text: &str) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut start = None;
    for (ix, c) in text.char_indices() {
        let inside = c.is_alphanumeric() || (start.is_some() && matches!(c, '\'' | '’'));
        match (inside, start) {
            (true, None) => start = Some(ix),
            (false, Some(from)) => {
                words.push((from, ix));
                start = None;
            }
            _ => {}
        }
    }
    words.extend(start.map(|from| (from, text.len())));
    words
}

fn letters(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// What gets pasted: the user's corrections, then numbers as digits.
pub fn write(heard: &str, list: &str) -> String {
    numbers::digits(&correct(heard, list))
}

/// Applies the user's list. Each line is a spelling, optionally followed by
/// what the model hears instead: `kubectl: cube cuddle, cube control`.
/// Spacing, hyphens and capitals never matter, so `Riverlab` alone also
/// fixes "River Lab" and "river-lab".
pub fn correct(text: &str, list: &str) -> String {
    let mut rules: Vec<(String, &str)> = Vec::new();
    for line in list.lines() {
        let (spelling, heard) = line.split_once(':').unwrap_or((line, ""));
        let spelling = spelling.trim();
        for form in std::iter::once(spelling).chain(heard.split(',')) {
            let form = letters(form);
            if !form.is_empty() && !spelling.is_empty() {
                rules.push((form, spelling));
            }
        }
    }
    let words = words(text);
    let mut result = String::with_capacity(text.len());
    let mut copied = 0;
    let mut ix = 0;
    while ix < words.len() {
        let found = (1..=5.min(words.len() - ix)).rev().find_map(|count| {
            let run = &words[ix..ix + count];
            let joined = run.windows(2).all(|pair| {
                text[pair[0].1..pair[1].0]
                    .chars()
                    .all(|c| matches!(c, ' ' | '-'))
            });
            let (from, to) = (run[0].0, run[count - 1].1);
            // "kubectl's" is still kubectl.
            let owner = ["'s", "’s"]
                .iter()
                .find_map(|s| text[from..to].strip_suffix(s))
                .unwrap_or(&text[from..to]);
            let heard = letters(owner);
            joined
                .then(|| rules.iter().find(|(form, _)| *form == heard))
                .flatten()
                .map(|(_, spelling)| (from, from + owner.len(), *spelling, count))
        });
        if let Some((from, to, spelling, count)) = found {
            result.push_str(&text[copied..from]);
            result.push_str(spelling);
            copied = to;
            ix += count;
        } else {
            ix += 1;
        }
    }
    result.push_str(&text[copied..]);
    result
}

/// The Light level: drops filler sounds and stumbles such as "we should, we
/// should". Instant, and no model runs.
pub fn tidy(text: &str) -> String {
    let mut text = text.trim().to_string();
    while let Some((from, to)) = stumble(&text) {
        let capital = text[from..to].starts_with(char::is_uppercase);
        text.replace_range(from..to, "");
        if capital {
            capitalize_at(&mut text, from);
        }
    }
    text.trim().to_string()
}

/// The first range to delete, if any.
fn stumble(text: &str) -> Option<(usize, usize)> {
    const FILLERS: [&str; 7] = ["um", "umm", "uh", "uhh", "erm", "uhm", "hmm"];
    // Single words that are safe to drop when doubled. "Very very" and
    // "had had" can be deliberate.
    const DOUBLED: [&str; 26] = [
        "the", "a", "an", "to", "of", "in", "on", "at", "for", "and", "but", "or", "i", "we",
        "you", "it", "is", "are", "was", "my", "this", "with", "if", "so", "they", "he",
    ];
    let words = words(text);
    let word = |ix: usize| text[words[ix].0..words[ix].1].to_lowercase();
    for ix in 0..words.len() {
        if FILLERS.contains(&word(ix).as_str()) {
            let from = words[ix].0;
            let after = &text[words[ix].1..];
            let gap = after.len() - after.trim_start_matches([',', ' ', '…']).len();
            let ends = after[gap..].is_empty() || after[gap..].starts_with(['.', '!', '?']);
            // At the end of a sentence, take the space before it instead.
            let before = text[..from].trim_end_matches([',', ' ']).len();
            return Some(if ends {
                (before, words[ix].1 + gap)
            } else {
                (from, words[ix].1 + gap)
            });
        }
        for count in (1..=4).rev() {
            if ix + 2 * count > words.len() {
                continue;
            }
            let same = (0..count).all(|n| word(ix + n) == word(ix + count + n));
            let unbroken = (ix..ix + 2 * count - 1).all(|n| {
                text[words[n].1..words[n + 1].0]
                    .chars()
                    .all(|c| matches!(c, ' ' | ',' | '…' | '-'))
            });
            if same && unbroken && (count > 1 || DOUBLED.contains(&word(ix).as_str())) {
                return Some((words[ix].0, words[ix + count].0));
            }
        }
    }
    None
}

fn capitalize_at(text: &mut String, at: usize) {
    if let Some(first) = text[at..].chars().next() {
        text.replace_range(at..at + first.len_utf8(), &first.to_uppercase().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "OpenFree\nmailserver\nkubectl: cube cuddle, cube control\nRiverlab";

    #[test]
    fn corrections_fix_names() {
        assert_eq!(
            correct(
                "Check the open free board, push to mail server, then update Kubectl and River Lab.",
                LIST
            ),
            "Check the OpenFree board, push to mailserver, then update kubectl and Riverlab."
        );
        assert_eq!(
            correct("Deploy Cube Cuddle now", LIST),
            "Deploy kubectl now"
        );
        assert_eq!(
            correct("Kubectl's index, river-lab", LIST),
            "kubectl's index, Riverlab"
        );
    }

    #[test]
    fn corrections_leave_other_text_alone() {
        for text in [
            "The door is open. Free coffee!",
            "open, free and easy",
            "The server is slow",
            "",
            "Café déjà vu…",
        ] {
            assert_eq!(correct(text, LIST), text);
        }
        assert_eq!(correct("open free", ""), "open free");
        assert_eq!(correct("open free", ":\n : x\n"), "open free");
    }

    #[test]
    fn tidy_removes_stumbles() {
        assert_eq!(
            tidy("So, I was thinking we should, we should send the the draft."),
            "So, I was thinking we should send the draft."
        );
        assert_eq!(tidy("Um, hey, uh, can you check?"), "Hey, can you check?");
        assert_eq!(tidy("I agree, um."), "I agree.");
        assert_eq!(tidy("We should We should go"), "We should go");
        assert_eq!(tidy("um"), "");
    }

    #[test]
    fn tidy_keeps_deliberate_repeats() {
        for text in [
            "It is very very good.",
            "She had had enough.",
            "We'll take the car, we'll take the Mazda 3 out.",
            "No, no, wait.",
            "I know that that is true.",
        ] {
            assert_eq!(tidy(text), text);
        }
    }
}
