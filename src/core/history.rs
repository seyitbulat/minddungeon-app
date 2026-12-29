use crate::core::canvas::Canvas;
use std::mem;

pub const HISTORY_LIMIT: usize = 100;

/// Bounded undo/redo stack storing canvas snapshots.
#[derive(Default)]
pub struct History {
    undo: Vec<Canvas>,
    redo: Vec<Canvas>,
}

impl History {
    /// Records the canvas state as it was before a mutation, clearing any redo history.
    pub fn record(&mut self, before: Canvas) {
        self.redo.clear();
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(before);
    }

    /// Whether there is a step to take back.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether there is an undone step to bring back.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Restores the previous canvas snapshot, pushing `current` onto the redo stack.
    pub fn undo(&mut self, current: &mut Canvas) -> bool {
        step(&mut self.undo, &mut self.redo, current)
    }

    /// Reapplies an undone canvas snapshot, pushing `current` onto the undo stack.
    pub fn redo(&mut self, current: &mut Canvas) -> bool {
        step(&mut self.redo, &mut self.undo, current)
    }
}

fn step(from: &mut Vec<Canvas>, to: &mut Vec<Canvas>, current: &mut Canvas) -> bool {
    let Some(snapshot) = from.pop() else {
        return false;
    };
    to.push(mem::replace(current, snapshot));
    true
}
