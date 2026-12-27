// SPDX-License-Identifier: AGPL-3.0-or-later

use lopdf::{Document, Object, Stream, dictionary};
use notenwart_core::pdf::{PdfError, extract, page_count, part};

/// Pages of growing width; the first has its size from the root.
fn sample_pdf(pages: u32) -> Vec<u8> {
    let mut document = Document::with_version("1.7");
    let root = document.new_object_id();
    let middle = document.new_object_id();
    let mut kids = Vec::new();
    for n in 1..=pages {
        let content = document.add_object(Stream::new(dictionary! {}, b"0 0 m".to_vec()));
        let mut page = dictionary! { "Type" => "Page", "Parent" => middle, "Contents" => content };
        if n > 1 {
            page.set("MediaBox", vec![0.into(), 0.into(), (100 * n as i64).into(), 800.into()]);
        }
        kids.push(Object::Reference(document.add_object(page)));
    }
    document.objects.insert(
        middle,
        Object::Dictionary(
            dictionary! { "Type" => "Pages", "Parent" => root, "Kids" => kids, "Count" => pages as i64 },
        ),
    );
    document.objects.insert(
        root,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(middle)],
            "Count" => pages as i64,
            "MediaBox" => vec![0.into(), 0.into(), 100.into(), 800.into()],
        }),
    );
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    document.trailer.set("Root", catalog);
    let mut out = Vec::new();
    document.save_to(&mut out).unwrap();
    out
}

/// Width of every page in order, following inherited MediaBoxes.
fn page_widths(bytes: &[u8]) -> Vec<i64> {
    let document = Document::load_mem(bytes).unwrap();
    document
        .get_pages()
        .values()
        .map(|&page| {
            let mut node = document.get_dictionary(page).unwrap();
            loop {
                if let Ok(media_box) = node.get(b"MediaBox") {
                    return media_box.as_array().unwrap()[2].as_i64().unwrap();
                }
                node = document.get_dictionary(node.get(b"Parent").unwrap().as_reference().unwrap()).unwrap();
            }
        })
        .collect()
}

#[test]
fn counts_pages() {
    assert_eq!(page_count(&sample_pdf(3)).unwrap(), 3);
}

#[test]
fn rejects_non_pdf() {
    assert!(matches!(page_count(b"hello"), Err(PdfError::Unreadable(_))));
}

#[test]
fn extracts_pages_in_given_order_with_inherited_media_box() {
    let part = extract(&sample_pdf(4), &[3, 1]).unwrap();
    assert_eq!(page_count(&part).unwrap(), 2);
    assert_eq!(page_widths(&part), vec![300, 100]);
}

#[test]
fn missing_page_is_an_error() {
    assert!(matches!(extract(&sample_pdf(2), &[3]), Err(PdfError::NoSuchPage(3))));
}

#[test]
fn parts_of_the_same_pages_are_two_files() {
    let source = sample_pdf(3);
    let (one, two) =
        (part(&source, &[2], "Märsche – Horn 1", [1; 16]).unwrap(), part(&source, &[2], "X", [2; 16]).unwrap());
    assert_ne!(one, two);
    assert_eq!(page_widths(&one), page_widths(&two));
    let document = Document::load_mem(&one).unwrap();
    let info = document.get_dictionary(document.trailer.get(b"Info").unwrap().as_reference().unwrap()).unwrap();
    assert_eq!(lopdf::decode_text_string(info.get(b"Title").unwrap()).unwrap(), "Märsche – Horn 1");
    // Made again from the same it is the same.
    assert_eq!(one, part(&source, &[2], "Märsche – Horn 1", [1; 16]).unwrap());
}
