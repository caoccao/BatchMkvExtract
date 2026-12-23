/*
*   Copyright (c) 2026-2027. caoccao.com Sam Cao
*   All rights reserved.

*   Licensed under the Apache License, Version 2.0 (the "License");
*   you may not use this file except in compliance with the License.
*   You may obtain a copy of the License at

*   http://www.apache.org/licenses/LICENSE-2.0

*   Unless required by applicable law or agreed to in writing, software
*   distributed under the License is distributed on an "AS IS" BASIS,
*   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
*   See the License for the specific language governing permissions and
*   limitations under the License.
*/

//! Word keys in path fields stop on both sides of each group of separators.
//! Movement, selection and deletion use the same UTF-8 byte offsets.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// The arrow key pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
  Left,
  Right,
}

/// Count one run of text or separators in the direction of travel. Classify
/// whole graphemes so combining marks stay with their base letters.
fn run_len<'a>(mut graphemes: impl Iterator<Item = &'a str>) -> Option<usize> {
  let is_word = |grapheme: &str| grapheme.chars().any(char::is_alphanumeric);
  let first = graphemes.next()?;
  let word = is_word(first);
  let rest = graphemes.take_while(|g| is_word(g) == word);
  Some(first.len() + rest.map(str::len).sum::<usize>())
}

/// The nearest path boundary strictly to the left or right of the caret.
fn word_stop(value: &str, caret: usize, direction: Direction) -> Option<usize> {
  match direction {
    Direction::Left => Some(caret - run_len(value.get(..caret)?.graphemes(true).rev())?),
    Direction::Right => Some(caret + run_len(value.get(caret..)?.graphemes(true))?),
  }
}

/// A text selection: `range` in byte offsets, `reversed` when the caret is at
/// its start (a backward selection).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
  pub range: Range<usize>,
  pub reversed: bool,
}

impl Selection {
  /// The end the caret is at.
  pub fn caret(&self) -> usize {
    if self.reversed {
      self.range.start
    } else {
      self.range.end
    }
  }

  /// The end that stays when the selection is extended.
  fn anchor(&self) -> usize {
    if self.reversed {
      self.range.end
    } else {
      self.range.start
    }
  }
}

/// What a word key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordCommand {
  /// Ctrl/Option+Arrow.
  Move,
  /// With Shift.
  Select,
  /// Ctrl/Option+Backspace (left) and +Delete (right).
  Delete,
}

/// Move from the caret or extend from the anchor. For deletion, select the
/// run for the input to remove. An existing selection already does that.
pub fn word_command(
  value: &str,
  selection: &Selection,
  direction: Direction,
  command: WordCommand,
) -> Option<Selection> {
  if command == WordCommand::Delete && !selection.range.is_empty() {
    return None;
  }
  let caret = selection.caret();
  let stop = word_stop(value, caret, direction)?;
  let selection = match command {
    WordCommand::Move => Selection {
      range: stop..stop,
      reversed: false,
    },
    WordCommand::Select => {
      let anchor = selection.anchor();
      Selection {
        range: anchor.min(stop)..anchor.max(stop),
        reversed: stop < anchor,
      }
    }
    WordCommand::Delete => Selection {
      range: caret.min(stop)..caret.max(stop),
      reversed: false,
    },
  };
  Some(selection)
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Check both directions from every position, including inside a run.
  fn check_stops(value: &str, stops: &[usize]) {
    for caret in value.char_indices().map(|(index, _)| index).chain([value.len()]) {
      assert_eq!(
        word_stop(value, caret, Direction::Left),
        stops.iter().copied().rfind(|&stop| stop < caret),
        "left from {caret} in {value:?}"
      );
      assert_eq!(
        word_stop(value, caret, Direction::Right),
        stops.iter().copied().find(|&stop| stop > caret),
        "right from {caret} in {value:?}"
      );
    }
  }

  #[test]
  fn paths_stop_on_both_sides_of_each_separator_group() {
    check_stops("aaa.bbb.ccc", &[0, 3, 4, 7, 8, 11]);
    check_stops("aaa...bbb", &[0, 3, 6, 9]);
    check_stops(
      r"C:\My Videos\Movie.2024.1080p.mkv",
      &[0, 1, 3, 5, 6, 12, 13, 18, 19, 23, 24, 29, 30, 33],
    );
    check_stops("../a._- /b...", &[0, 3, 4, 9, 10, 13]);
    check_stops("...", &[0, 3]);
    check_stops("", &[0]);
  }

  #[test]
  fn path_stops_use_utf8_offsets_and_keep_graphemes_whole() {
    check_stops("字幕..１２", &[0, 6, 8, 14]);
    let path = "Cafe\u{301}.mkv";
    assert_eq!(word_stop(path, 0, Direction::Right), Some(6));
    assert_eq!(word_stop(path, 6, Direction::Left), Some(0));
    assert_eq!(word_stop(path, 5, Direction::Left), None);
    assert_eq!(word_stop(path, path.len() + 1, Direction::Right), None);
  }

  fn selection(range: Range<usize>, reversed: bool) -> Selection {
    Selection { range, reversed }
  }

  #[test]
  fn moves_from_the_caret_and_extends_from_the_anchor() {
    let value = "aaa...bbb";
    let selected = selection(3..6, true);
    assert_eq!(
      word_command(value, &selected, Direction::Right, WordCommand::Move),
      Some(selection(6..6, false))
    );
    assert_eq!(
      word_command(value, &selected, Direction::Left, WordCommand::Select),
      Some(selection(0..6, true))
    );
    assert_eq!(
      word_command(value, &selected, Direction::Right, WordCommand::Select),
      Some(selection(6..6, false))
    );
  }

  #[test]
  fn deletes_to_the_next_stop_unless_text_is_selected() {
    let delete = |range, direction| word_command("aaa...bbb", &selection(range, false), direction, WordCommand::Delete);
    assert_eq!(delete(6..6, Direction::Left), Some(selection(3..6, false)));
    assert_eq!(delete(3..3, Direction::Right), Some(selection(3..6, false)));
    assert_eq!(delete(4..4, Direction::Left), Some(selection(3..4, false)));
    assert_eq!(delete(1..5, Direction::Right), None);
  }
}
