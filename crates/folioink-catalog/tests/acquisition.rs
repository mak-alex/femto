use folioink_catalog::{BookFormat, Catalog};
use serde_json::json;

#[test]
fn direct_download_choices_keep_first_usable_url_of_each_format() {
    let links = [
        ("application/fb2+zip", "/b/123/fb2"),
        ("application/epub+zip", "/b/123/epub"),
        ("application/x-fictionbook+xml", "book.fb2"),
        ("TEXT/plain; charset=utf-8", "/book.txt"),
        ("application/zip", "/book.fb2.zip"),
        ("application/x-fb2+zip", "/second"),
    ];
    let document = json!({
        "metadata":{"title":"Books"},
        "links":[{"href":"/list", "rel":"self"}],
        "publications":[{"metadata":{"title":"One"}, "links":links.map(|(media, path)| json!({
            "href":path, "type":media, "rel":"http://opds-spec.org/acquisition"
        }))}]
    });
    let feed = Catalog::parse(
        &serde_json::to_vec(&document).unwrap(),
        "https://example.org/list",
    )
    .unwrap();
    let book = &feed.publications[0];
    assert_eq!(
        book.downloads().collect::<Vec<_>>(),
        [
            (BookFormat::Fb2Zip, "https://example.org/b/123/fb2"),
            (BookFormat::Epub, "https://example.org/b/123/epub"),
            (BookFormat::Fb2, "https://example.org/book.fb2"),
            (BookFormat::Txt, "https://example.org/book.txt")
        ]
    );
    assert_eq!(
        book.links[4].direct_book(),
        Some((BookFormat::Fb2Zip, "https://example.org/book.fb2.zip"))
    );
    assert!(book.links[0].direct_epub().is_none());
}

#[test]
fn standalone_publication_does_not_expose_indirect_or_paid_links() {
    let mut document = json!({
        "metadata":{"title":{"ru":"Книга", "en":"Book"},"author":"Автор"},
        "links":[
            {"href":"book.txt","type":"text/plain","rel":"download"},
            {"href":"paid.fb2","type":"application/x-fictionbook+xml","rel":"download","properties":{"price":{"value":1}}},
            {"href":"borrow","type":"application/epub+zip","rel":["download","http://opds-spec.org/acquisition/borrow"]},
            {"href":"preview","type":"application/fb2+zip","rel":["download","preview"]},
            {"href":"encrypted","type":"application/fb2+zip","rel":"download","properties":{"encrypted":{}}},
            {"href":"indirect","type":"application/fb2+zip","rel":"download","properties":{"indirectAcquisition":[]}},
            {"href":"unknown.zip","type":"application/zip","rel":"download"},
            {"href":"data:text/plain,hello","type":"text/plain","rel":"download"}
        ]
    });
    let feed = Catalog::parse(
        &serde_json::to_vec(&document).unwrap(),
        "https://example.org/book/1",
    )
    .unwrap();
    assert_eq!(feed.title, "Книга");
    assert_eq!(feed.publications[0].authors, ["Автор"]);
    assert_eq!(
        feed.publications[0].downloads().collect::<Vec<_>>(),
        [(BookFormat::Txt, "https://example.org/book/book.txt")]
    );
    document["links"] = json!([{"href":"not-a-book","rel":"self"}]);
    assert!(
        Catalog::parse(
            &serde_json::to_vec(&document).unwrap(),
            "https://example.org/book/1"
        )
        .is_err()
    );
}
