//! Structural (parse) and semantic validation. Always runs before render;
//! a document with any error is never rendered.

#![allow(clippy::neg_cmp_op_on_partial_ord)]

mod parse;
pub(crate) mod read;
pub(crate) mod rules;

pub(crate) use parse::{classify, parse};
pub(crate) use rules::{check, transparency_conflict, MAX_ERRORS, MAX_FONT_SIZE};

#[cfg(test)]
mod tests;
