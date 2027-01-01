// Copyright 2027 the Parley Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A caret never stands inside a grapheme, however it gets there: by the arrow
//! keys, by a click, by a byte index or by deleting.

use std::borrow::ToOwned;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

use peniko::color::palette;

use super::test_builders::create_font_context;
use super::utils::ColorBrush;
use crate::{
    Affinity, Cursor, FontContext, FontFamily, LayoutContext, PlainEditor, PlainEditorDriver,
    StyleProperty,
};

/// Name, text of one grapheme, and the backspaces it takes to erase it.
const GRAPHEMES: &[(&str, &str, usize)] = &[
    (
        "ZWJ family",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}",
        1,
    ),
    ("flag", "\u{1F1EF}\u{1F1F5}", 1),
    ("heart + VS16", "\u{2764}\u{FE0F}", 1),
    ("skin tone", "\u{1F44B}\u{1F3FD}", 1),
    ("keycap", "1\u{FE0F}\u{20E3}", 1),
    (
        "tag flag",
        "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
        1,
    ),
    ("Latin e + acute", "e\u{301}", 1),
    ("Greek alpha + tonos", "\u{3B1}\u{301}", 1),
    ("Cyrillic i + breve", "\u{438}\u{306}", 1),
    ("kana ka + dakuten", "\u{304B}\u{3099}", 1),
    ("Hangul jamo", "\u{1100}\u{1161}\u{11A8}", 1),
    ("ideograph + variation selector", "\u{845B}\u{E0100}", 1),
    ("Arabic beh + shadda + fatha", "\u{628}\u{651}\u{64E}", 3),
    ("Hebrew bet + dagesh", "\u{5D1}\u{5BC}", 2),
    ("Thai ko kai + sara am", "\u{E01}\u{E33}", 2),
    ("Devanagari ka + i", "\u{915}\u{93F}", 2),
];

struct Env {
    fonts: FontContext,
    layouts: LayoutContext<ColorBrush>,
    editor: PlainEditor<ColorBrush>,
}

impl Env {
    fn new(text: &str) -> Self {
        let mut editor = PlainEditor::new(16.);
        let styles = editor.edit_styles();
        styles.insert(StyleProperty::FontFamily(FontFamily::named("Roboto")));
        styles.insert(StyleProperty::Brush(ColorBrush::new(palette::css::BLACK)));
        editor.set_text(text);
        let mut env = Self {
            fonts: create_font_context(),
            layouts: LayoutContext::new(),
            editor,
        };
        env.driver().refresh_layout();
        env
    }

    fn driver(&mut self) -> PlainEditorDriver<'_, ColorBrush> {
        self.editor.driver(&mut self.fonts, &mut self.layouts)
    }

    fn caret(&self) -> usize {
        self.editor.raw_selection().focus().index()
    }

    /// The caret's byte index after each step of `step`, until it stands still.
    /// Where the direction changes a step can move the caret to the other place
    /// that one index has; that is no new index.
    fn walk(&mut self, step: fn(&mut PlainEditorDriver<'_, ColorBrush>)) -> Vec<usize> {
        let mut carets = vec![self.caret()];
        for _ in 0..64 {
            let before = self.editor.raw_selection().focus();
            step(&mut self.driver());
            if self.editor.raw_selection().focus() == before {
                return carets;
            }
            if before.index() != self.caret() {
                carets.push(self.caret());
            }
        }
        panic!("the caret never stops: {carets:?}");
    }

    /// Every byte index a click along the first line puts the caret at, in the
    /// order of the clicks.
    fn clicks(&mut self) -> Vec<usize> {
        let mut carets = Vec::new();
        for step in -4..1200_i16 {
            self.driver().move_to_point(f32::from(step) * 0.25, 5.);
            if carets.last() != Some(&self.caret()) {
                carets.push(self.caret());
            }
        }
        carets
    }
}

/// `grapheme` between two letters, and the caret stops that text has.
fn between_letters(grapheme: &str) -> (String, Vec<usize>) {
    let text = ["a", grapheme, "b"].concat();
    let end = 1 + grapheme.len();
    (text, vec![0, 1, end, end + 1])
}

#[test]
fn arrow_keys_step_over_graphemes() {
    for (name, grapheme, _) in GRAPHEMES {
        let (text, stops) = between_letters(grapheme);
        let mut env = Env::new(&text);
        env.driver().move_to_text_start();
        let right = env.walk(|driver| driver.move_right());
        let mut left = env.walk(|driver| driver.move_left());
        left.reverse();
        if name.starts_with("Arabic") || name.starts_with("Hebrew") {
            // Between left-to-right letters the caret meets such a grapheme's
            // far edge first, so it need not visit every index both ways.
            for carets in [&right, &left] {
                assert_eq!(carets.first(), stops.first(), "{name}");
                assert_eq!(carets.last(), stops.last(), "{name}");
                assert!(
                    carets.iter().all(|caret| stops.contains(caret)),
                    "{name}: {carets:?}"
                );
            }
            continue;
        }
        assert_eq!(right, stops, "{name}");
        assert_eq!(left, stops, "{name}, leftwards");

        env.driver().move_to_text_start();
        env.driver().move_right();
        env.driver().select_right();
        assert_eq!(env.editor.selected_text(), Some(*grapheme), "{name}");
    }
}

#[test]
fn arrow_keys_step_over_graphemes_right_to_left() {
    // Three Hebrew letters, the middle one with two marks.
    let text = "\u{5D0}\u{5D1}\u{5BC}\u{5B8}\u{5D2}";
    let mut env = Env::new(text);
    env.driver().move_to_text_start();
    assert_eq!(env.walk(|driver| driver.move_left()), [0, 2, 8, 10]);
    assert_eq!(env.walk(|driver| driver.move_right()), [10, 8, 2, 0]);
    let clicks = env.clicks();
    assert!(
        clicks.iter().all(|caret| [0, 2, 8, 10].contains(caret)),
        "{clicks:?}"
    );
}

#[test]
fn words_are_found_in_right_to_left_text_with_marks() {
    // Two words, each ending in a letter with a mark.
    let text = "\u{5D0}\u{5D1}\u{5BC} \u{5D2}\u{5D3}\u{5B8}";
    let mut env = Env::new(text);
    env.driver().move_to_text_end();
    env.driver().backdelete_word();
    assert_eq!(env.editor.raw_text().to_string(), "\u{5D0}\u{5D1}\u{5BC} ");
}

#[test]
fn clicks_land_on_the_nearer_edge_of_a_grapheme() {
    for (name, grapheme, _) in GRAPHEMES {
        let (text, stops) = between_letters(grapheme);
        let mut env = Env::new(&text);
        let clicks = env.clicks();
        assert!(
            clicks.iter().all(|caret| stops.contains(caret)),
            "{name}: {clicks:?}"
        );
    }

    // Left to right the whole grapheme is one target, split in its middle.
    let (text, stops) = between_letters(GRAPHEMES[0].1);
    let mut env = Env::new(&text);
    assert_eq!(env.clicks(), stops);
    let layout = env.driver().layout().clone();
    let edge = |index| {
        Cursor::from_byte_index(&layout, index, Affinity::Downstream)
            .geometry(&layout, 0.)
            .x0 as f32
    };
    let (left, right) = (edge(stops[1]), edge(stops[2]));
    assert!(right > left);
    let middle = (left + right) / 2.;
    assert_eq!(
        Cursor::from_point(&layout, middle - 0.1, 5.).index(),
        stops[1]
    );
    assert_eq!(
        Cursor::from_point(&layout, middle + 0.1, 5.).index(),
        stops[2]
    );
}

#[test]
fn a_byte_index_inside_a_grapheme_moves_to_its_start() {
    for (name, grapheme, _) in GRAPHEMES {
        let (text, stops) = between_letters(grapheme);
        let mut env = Env::new(&text);
        let layout = env.driver().layout().clone();
        for (index, _) in text.char_indices() {
            let expected = stops.iter().rfind(|stop| **stop <= index).copied();
            let caret = Cursor::from_byte_index(&layout, index, Affinity::Downstream).index();
            assert_eq!(Some(caret), expected, "{name} at {index}");
        }
    }
}

#[test]
fn a_style_change_inside_a_grapheme_does_not_split_it() {
    let text = "ae\u{301}b";
    let mut env = Env::new(text);
    env.editor.set_range_styles(vec![(
        2..4,
        StyleProperty::Brush(ColorBrush::new(palette::css::RED)),
    )]);
    env.driver().refresh_layout();
    env.driver().move_to_text_start();
    assert_eq!(env.walk(|driver| driver.move_right()), [0, 1, 4, 5]);
    assert_eq!(env.walk(|driver| driver.move_left()), [5, 4, 1, 0]);
}

#[test]
fn a_crlf_is_one_step_and_one_deletion() {
    let mut env = Env::new("a\r\nb");
    env.driver().move_to_text_start();
    assert_eq!(env.walk(|driver| driver.move_right()), [0, 1, 3, 4]);
    assert_eq!(env.walk(|driver| driver.move_left()), [4, 3, 1, 0]);
    // A click past the end of the first line stays on it.
    assert_eq!(env.clicks(), [0, 1]);

    env.driver().move_to_byte(3);
    env.driver().backdelete();
    assert_eq!(env.editor.raw_text(), "ab");

    let mut env = Env::new("a\r\nb");
    env.driver().move_to_byte(1);
    env.driver().delete();
    assert_eq!(env.editor.raw_text(), "ab");
}

#[test]
fn backspace_takes_marks_one_by_one_only_where_they_are_typed_so() {
    for (name, grapheme, presses) in GRAPHEMES {
        let (text, _) = between_letters(grapheme);
        let mut env = Env::new(&text);
        env.driver().move_to_byte(1 + grapheme.len());
        let mut left = (*grapheme).to_owned();
        for press in 1..=*presses {
            env.driver().backdelete();
            if *presses == 1 {
                left.clear();
            } else {
                left.pop();
            }
            assert_eq!(
                env.editor.raw_text(),
                ["a", &left, "b"].concat(),
                "{name}, press {press}"
            );
            assert_eq!(env.caret(), 1 + left.len(), "{name}, press {press}");
        }
        assert_eq!(left, "", "{name}");
    }
}

#[test]
fn delete_takes_a_whole_grapheme_in_every_script() {
    for (name, grapheme, _) in GRAPHEMES {
        let (text, _) = between_letters(grapheme);
        let mut env = Env::new(&text);
        env.driver().move_to_byte(1);
        env.driver().delete();
        assert_eq!(env.editor.raw_text().to_string(), "ab", "{name}");
    }
}
