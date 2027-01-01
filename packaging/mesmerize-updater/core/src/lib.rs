// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! What both halves of Mesmerize Update share: how a set of updates is read, judged and recorded (root's half, `updaterd`),
//! and how that record is turned into one plain sentence (the window and the tray icon, which only ever read).

pub mod judge;
pub mod news;
pub mod pacman;
pub mod state;
pub mod words;
