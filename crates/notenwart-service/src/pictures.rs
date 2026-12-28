// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pictures of the pages of PDFs. This module alone knows what draws them – aktujo, in a process of its own for each
//! page, since a PDF can be made to break what draws it –, so that something else can: whoever uses it gives a PDF and
//! gets a finished picture.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, PoisonError},
};

use aktujo_service::{AppError, Sha256Hash, VersionFile, page_png};

use crate::{Refusal, Result};

/// How many PDFs are kept at hand: the split editor asks for every page of one, several at once.
const KEPT: usize = 4;

/// How large a picture of a page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// To tell pages apart.
    Small,
    /// To read it.
    Large,
}

impl Size {
    /// How many pixels across at most: 36 and 150 for an inch of a sheet of A4.
    fn width(self) -> u32 {
        match self {
            Self::Small => 300,
            Self::Large => 1240,
        }
    }
}

/// A picture as it is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

/// PDFs at hand, the one asked for last first.
type Kept = VecDeque<(Sha256Hash, Arc<VersionFile>)>;

/// The pictures, with a few PDFs kept at hand.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pictures {
    kept: Arc<Mutex<Kept>>,
}

impl Pictures {
    /// The page `page` (from 1) of a PDF with so many `pages`, which `read` gives if it is not at hand. Takes its time.
    pub(crate) fn page(
        &self,
        file: Sha256Hash,
        read: impl FnOnce() -> Result<Vec<u8>>,
        (page, pages): (u32, i32),
        size: Size,
    ) -> Result<Picture> {
        let index = page.checked_sub(1).filter(|index| i64::from(*index) < i64::from(pages));
        let index = index.ok_or(Refusal::UnknownPage)?;
        let document = match self.at_hand(&file) {
            Some(document) => document,
            None => {
                let document = Arc::new(VersionFile::new("", "application/pdf", read()?));
                let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
                kept.push_front((file, document.clone()));
                kept.truncate(KEPT);
                document
            }
        };
        let bytes = page_png(&document, index as usize, size.width()).map_err(|error| match error {
            AppError::Scan(why) => Refusal::NotPdf(why).into(),
            error => crate::Error::from(error),
        })?;
        Ok(Picture { media_type: "image/png", bytes })
    }

    /// A PDF at hand, which becomes the last one to go.
    fn at_hand(&self, file: &Sha256Hash) -> Option<Arc<VersionFile>> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept.iter().position(|(known, _)| known == file)?;
        let found = kept.remove(at)?;
        let document = found.1.clone();
        kept.push_front(found);
        Some(document)
    }
}
