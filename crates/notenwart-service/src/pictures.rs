// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pictures of the pages of PDFs. This module alone knows what draws them – `aktujo-scan` for now –, so that something
//! else can: whoever uses it gives a PDF and gets a finished picture.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, PoisonError},
};

use aktujo_scan::{Document, ScanError};
use aktujo_service::Sha256Hash;

use crate::{Error, Refusal, Result};

/// How many PDFs are kept open: the split editor asks for every page of one, several at once.
const OPEN: usize = 4;

/// How large a picture of a page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// To tell pages apart: about 300 pixels across a sheet of A4.
    Small,
    /// To read it.
    Large,
}

impl Size {
    /// Pixels per inch.
    fn dpi(self) -> f32 {
        match self {
            Self::Small => 36.0,
            Self::Large => 150.0,
        }
    }
}

/// A picture as it is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

/// PDFs that are open, the one asked for last first.
type Opened = VecDeque<(Sha256Hash, Arc<Document>)>;

/// The pictures, with a few PDFs kept open.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pictures {
    open: Arc<Mutex<Opened>>,
}

impl Pictures {
    /// The page `page` (from 1) of a PDF, which `read` gives if it is not open. Takes its time.
    pub(crate) fn page(
        &self,
        file: Sha256Hash,
        read: impl FnOnce() -> Result<Vec<u8>>,
        page: u32,
        size: Size,
    ) -> Result<Picture> {
        let document = match self.opened(&file) {
            Some(document) => document,
            None => {
                let document = Arc::new(Document::open(&read()?, "application/pdf").map_err(broken)?);
                let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
                open.push_front((file, document.clone()));
                open.truncate(OPEN);
                document
            }
        };
        let index = page.checked_sub(1).ok_or(Refusal::UnknownPage)?;
        let drawn = document.page(index as usize, size.dpi()).map_err(broken)?;
        let written = aktujo_scan::write(&[drawn], false).map_err(broken)?;
        Ok(Picture { media_type: written.media_type, bytes: written.bytes })
    }

    /// A PDF that is open, which becomes the last one to be closed.
    fn opened(&self, file: &Sha256Hash) -> Option<Arc<Document>> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let at = open.iter().position(|(known, _)| known == file)?;
        let found = open.remove(at)?;
        let document = found.1.clone();
        open.push_front(found);
        Some(document)
    }
}

fn broken(error: ScanError) -> Error {
    match error {
        ScanError::NoPage(_) => Refusal::UnknownPage.into(),
        error => Refusal::NotPdf(error.to_string()).into(),
    }
}
