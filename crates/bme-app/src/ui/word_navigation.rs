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

//! Word keys in output paths, tool paths and filename templates. The interceptor
//! checks the winning binding before the input handles it, so platform
//! shortcuts and user overrides still apply.

use gpui_kit::component::WindowExt;
use gpui_kit::component::input::{
  AnyInputState, DeleteToNextWordEnd, DeleteToPreviousWordStart, MoveToNextWord, MoveToPreviousWord,
  SelectToNextWordEnd, SelectToPreviousWordStart,
};
use gpui_kit::*;

use crate::domain::word_navigation::{Direction, Selection, WordCommand, word_command};

/// gpui-kit's key context of its text inputs.
const INPUT_CONTEXT: &str = "Input";

/// The key context of an element around a field that holds a path.
pub const PATH_CONTEXT: &str = "PathField";

/// Installs the interceptor for the whole application.
pub fn install(cx: &mut App) {
  cx.intercept_keystrokes(|event, window, cx| {
    if on_keystroke(event, window, cx) {
      cx.stop_propagation();
    }
  })
  .detach();
}

/// `true` when the key was handled here.
fn on_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
  let Some((direction, command)) = word_key(event, cx) else {
    return false;
  };
  let Some(AnyInputState::Input(input)) = window.focused_input(cx) else {
    return false;
  };
  input.update(cx, |state, cx| {
    if state.presentation().is_masked()
      || (command == WordCommand::Delete && !state.is_editable())
      || state.marked_text_range(window, cx).is_some()
    {
      return false;
    }
    let selection = Selection {
      range: state.selected_range(),
      reversed: state.is_selection_reversed(),
    };
    let Some(next) = word_command(&state.value(), &selection, direction, command) else {
      return false;
    };
    state.set_selected_range_with_direction(next.range, next.reversed, cx);
    // Let gpui-kit delete the selected text so undo restores it.
    command != WordCommand::Delete
  })
}

/// The word action the keymap runs for the key in a path input, if any.
fn word_key(event: &KeystrokeEvent, cx: &App) -> Option<(Direction, WordCommand)> {
  let in_context = |name| event.context_stack.iter().any(|context| context.contains(name));
  if !in_context(PATH_CONTEXT) || !in_context(INPUT_CONTEXT) {
    return None;
  }
  let (bindings, _) = cx
    .key_bindings()
    .borrow()
    .bindings_for_input(std::slice::from_ref(&event.keystroke), &event.context_stack);
  let action = bindings.first()?.action().as_any();
  let key = if action.is::<MoveToPreviousWord>() {
    (Direction::Left, WordCommand::Move)
  } else if action.is::<MoveToNextWord>() {
    (Direction::Right, WordCommand::Move)
  } else if action.is::<SelectToPreviousWordStart>() {
    (Direction::Left, WordCommand::Select)
  } else if action.is::<SelectToNextWordEnd>() {
    (Direction::Right, WordCommand::Select)
  } else if action.is::<DeleteToPreviousWordStart>() {
    (Direction::Left, WordCommand::Delete)
  } else if action.is::<DeleteToNextWordEnd>() {
    (Direction::Right, WordCommand::Delete)
  } else {
    return None;
  };
  Some(key)
}

#[cfg(test)]
mod tests {
  use std::ops::Range;

  use core::prelude::v1::test;
  use gpui_kit::component::input::{Input, InputState, MoveToEnd, Textarea, TextareaState};
  use gpui_kit::component::v_flex;
  use gpui_kit::test::TestWindowExt;

  use super::*;

  /// The word modifier: Option on macOS, Ctrl on Windows and Linux.
  const WORD: &str = if cfg!(target_os = "macos") { "alt" } else { "ctrl" };
  const UNDO: &str = if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" };

  fn key(name: &str) -> String {
    format!("{WORD}-{name}")
  }

  struct Fields {
    input: Entity<InputState>,
    area: Entity<TextareaState>,
    masked: Entity<InputState>,
    path: Entity<InputState>,
  }

  impl Render for Fields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
      v_flex()
        .size_full()
        .child(Input::new(&self.input))
        .child(Textarea::new(&self.area))
        .child(div().key_context(PATH_CONTEXT).child(Input::new(&self.masked)))
        .child(div().key_context(PATH_CONTEXT).child(Input::new(&self.path)))
    }
  }

  /// Which field a test types into.
  #[derive(Clone, Copy)]
  enum Field {
    Input,
    Area,
    Masked,
    Path,
  }

  struct Harness {
    handle: AnyWindowHandle,
    fields: Entity<Fields>,
  }

  impl Harness {
    /// Open a window with or without the path interceptor.
    fn open(cx: &mut TestAppContext, intercept: bool) -> Self {
      let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        if intercept {
          install(cx);
        }
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
          let input = cx.new(|cx| InputState::new(window, cx));
          let area = cx.new(|cx| TextareaState::new(window, cx));
          let masked = cx.new(|cx| InputState::new(window, cx).masked(true));
          let path = cx.new(|cx| InputState::new(window, cx));
          cx.new(|_| Fields {
            input,
            area,
            masked,
            path,
          })
        })
      });
      let (handle, fields) = cx.foreground_executor().block_test(opening).expect("open the window");
      cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.render_frame(cx);
      })
      .unwrap();
      Self { handle, fields }
    }

    fn window<R>(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
      cx.update_window(self.handle, |_, window, cx| f(window, cx)).unwrap()
    }

    /// Focuses `field`, types `text` and puts the caret at `caret`.
    fn type_in(&self, cx: &mut TestAppContext, field: Field, text: &str, caret: usize) {
      let fields = self.fields.clone();
      self.window(cx, |window, cx| {
        let fields = fields.read(cx);
        match field {
          Field::Input => fields.input.clone().update(cx, |state, cx| state.focus(window, cx)),
          Field::Area => fields.area.clone().update(cx, |state, cx| state.focus(window, cx)),
          Field::Masked => fields.masked.clone().update(cx, |state, cx| state.focus(window, cx)),
          Field::Path => fields.path.clone().update(cx, |state, cx| state.focus(window, cx)),
        }
      });
      cx.run_until_parked();
      self.window(cx, |window, cx| {
        window.render_frame(cx);
        window.input(text, cx);
      });
      cx.run_until_parked();
      self.select(cx, field, caret..caret, false);
    }

    fn select(&self, cx: &mut TestAppContext, field: Field, range: Range<usize>, reversed: bool) {
      let fields = self.fields.clone();
      self.window(cx, |window, cx| {
        let fields = fields.read(cx);
        match field {
          Field::Input | Field::Masked | Field::Path => {
            let state = match field {
              Field::Input => &fields.input,
              Field::Masked => &fields.masked,
              _ => &fields.path,
            };
            state.clone().update(cx, |state, cx| {
              state.set_selected_range_with_direction(range, reversed, cx)
            });
          }
          Field::Area => {
            fields.area.clone().update(cx, |state, cx| {
              state.set_selected_range_with_direction(range, reversed, cx)
            });
          }
        }
        window.render_frame(cx);
      });
    }

    /// The focused field's text and selection, as gpui-kit reports them.
    fn state(&self, cx: &mut TestAppContext) -> (String, Selection) {
      self.window(cx, |window, cx| match window.focused_input(cx) {
        Some(AnyInputState::Input(state)) => {
          let state = state.read(cx);
          (
            state.value().to_string(),
            snapshot(state.selected_range(), state.is_selection_reversed()),
          )
        }
        Some(AnyInputState::Textarea(state)) => {
          let state = state.read(cx);
          (
            state.value().to_string(),
            snapshot(state.selected_range(), state.is_selection_reversed()),
          )
        }
        _ => panic!("no focused field"),
      })
    }

    fn press(&self, cx: &mut TestAppContext, name: &str) -> (String, Selection) {
      self.window(cx, |window, cx| {
        window.press(name, cx);
        window.render_frame(cx);
      });
      cx.run_until_parked();
      self.state(cx)
    }

    /// The caret after each of `count` presses of `name`, as `a` or `a..b`
    /// (`r` when reversed).
    fn presses(&self, cx: &mut TestAppContext, name: &str, count: usize) -> Vec<String> {
      (0..count)
        .map(|_| {
          let (_, selection) = self.press(cx, name);
          let Selection { range, reversed } = selection;
          if range.is_empty() {
            range.start.to_string()
          } else {
            format!("{}..{}{}", range.start, range.end, if reversed { "r" } else { "" })
          }
        })
        .collect()
    }

    /// The text after each of `count` presses of `name`.
    fn edits(&self, cx: &mut TestAppContext, name: &str, count: usize) -> Vec<String> {
      (0..count).map(|_| self.press(cx, name).0).collect()
    }
  }

  fn snapshot(range: Range<usize>, reversed: bool) -> Selection {
    Selection { range, reversed }
  }

  #[gpui_kit::test]
  fn path_keys_visit_the_same_stops_in_reverse(cx: &mut TestAppContext) {
    let harness = Harness::open(cx, true);
    harness.type_in(cx, Field::Path, "aaa.bbb.ccc", 11);
    assert_eq!(harness.presses(cx, &key("left"), 6), ["8", "7", "4", "3", "0", "0"]);
    assert_eq!(harness.presses(cx, &key("right"), 6), ["3", "4", "7", "8", "11", "11"]);
  }

  #[gpui_kit::test]
  fn path_selection_and_deletion_use_whole_separator_groups(cx: &mut TestAppContext) {
    let harness = Harness::open(cx, true);
    harness.type_in(cx, Field::Path, "aaa..-bbb", 6);
    assert_eq!(harness.presses(cx, &key("shift-left"), 2), ["3..6r", "0..6r"]);
    assert_eq!(harness.presses(cx, &key("shift-right"), 3), ["3..6r", "6", "6..9"]);
    // Deleting an existing selection uses the input's normal edit.
    assert_eq!(harness.press(cx, &key("backspace")).0, "aaa..-");
    assert_eq!(harness.press(cx, &key("backspace")).0, "aaa");
    let (text, selection) = harness.press(cx, UNDO);
    assert_eq!(text, "aaa..-");
    assert_eq!(selection.range, 3..6);
    harness.select(cx, Field::Path, 0..0, false);
    assert_eq!(harness.edits(cx, &key("delete"), 2), ["..-", ""]);
  }

  #[gpui_kit::test]
  fn other_fields_keep_gpui_kits_word_keys(cx: &mut TestAppContext) {
    let mut runs = Vec::new();
    for intercept in [false, true] {
      let harness = Harness::open(cx, intercept);
      let mut run = Vec::new();
      for (field, text) in [(Field::Input, "1,234.567 abc.def"), (Field::Area, "abc\n123.456")] {
        harness.type_in(cx, field, text, text.len());
        run.push(harness.presses(cx, &key("left"), 5));
        run.push(harness.presses(cx, &key("right"), 5));
        run.push(harness.presses(cx, &key("shift-left"), 5));
        harness.select(cx, field, 0..0, false);
        run.push(harness.edits(cx, &key("delete"), 5));
      }
      runs.push(run);
    }
    assert_eq!(runs[0], runs[1]);
  }

  #[gpui_kit::test]
  fn a_masked_value_stays_one_word(cx: &mut TestAppContext) {
    let harness = Harness::open(cx, true);
    harness.type_in(cx, Field::Masked, "aaa.bbb", 0);
    assert_eq!(harness.presses(cx, &key("right"), 1), ["7"]);
  }

  #[gpui_kit::test]
  fn a_key_bound_to_another_action_is_left_alone(cx: &mut TestAppContext) {
    let harness = Harness::open(cx, true);
    // A later binding in the same context wins, as a user binding would.
    let right = if cfg!(target_os = "macos") {
      "alt-right"
    } else {
      "ctrl-right"
    };
    cx.update(|cx| cx.bind_keys([KeyBinding::new(right, MoveToEnd, Some(INPUT_CONTEXT))]));
    harness.type_in(cx, Field::Path, "aaa.bbb.ccc", 0);
    assert_eq!(harness.presses(cx, &key("right"), 1), ["11"]);
  }
}
