// SPDX-License-Identifier: AGPL-3.0-or-later
//! The rules of notenwart, without I/O: the roles of people, the instruments a library starts with, what an import of
//! people from a table does, what is accepted about works and parts, what a PDF says about itself, and what is done to PDFs
//! (counting and extracting pages, drawing markings).

pub mod guests;
pub mod import;
pub mod instruments;
pub mod loans;
pub mod looks;
pub mod markings;
pub mod news;
pub mod pdf;
pub mod programmes;
pub mod recognition;
pub mod recordings;
mod role;
pub mod sharing;
pub mod works;

pub use instruments::Language;
pub use role::Role;

/// The longest name of an ensemble, a programme or a label, in characters.
pub const NAME: usize = 120;
