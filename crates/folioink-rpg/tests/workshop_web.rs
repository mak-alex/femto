use folioink_rpg::{Status, scan, workshop::web};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn call(root: &Path, op: &str, json: Value) -> Value {
    let raw = web::handle(root, op, &serde_json::to_vec(&json).unwrap()).unwrap();
    serde_json::from_slice(&raw).unwrap()
}
fn images(root: &Path, project: &Value) -> Vec<(String, Vec<u8>)> {
    project["art"]
        .as_object()
        .unwrap()
        .keys()
        .map(|id| {
            let body = json!({"id":id, "sourceKey":project["sourceKey"]});
            let image = web::handle(root, "art", &serde_json::to_vec(&body).unwrap()).unwrap();
            assert_eq!(image.len(), 432 * 164 / 8);
            (id.clone(), image)
        })
        .collect()
}

#[test]
fn repeated_publication_keeps_all_text_images_and_original_progress() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let games = root.join("games");
    fs::create_dir(&games).unwrap();
    let bytes = include_bytes!("fixtures/Вий — Чёрная книга.fquest");
    fs::write(games.join("original.fquest"), bytes).unwrap();
    fs::write(
        games.join("older.fquest"),
        include_bytes!("fixtures/Вий — Три ночи.fquest"),
    )
    .unwrap();
    fs::write(games.join("broken.fquest"), b"invalid").unwrap();

    let shelf = scan(root).unwrap();
    let game = shelf.iter().find(|a| a.editable()).unwrap();
    game.start(0, 42).unwrap();
    let status = game.resume().unwrap().status();
    assert!(matches!(status, Status::Playing(_)));
    let saves = || {
        let mut files = fs::read_dir(root.join(".saves"))
            .unwrap()
            .map(|f| {
                let f = f.unwrap();
                (f.file_name(), fs::read(f.path()).unwrap())
            })
            .collect::<Vec<_>>();
        files.sort();
        files
    };
    let prior = saves();
    assert!(!prior.is_empty());
    let listed = call(root, "list", json!({}));
    assert_eq!(listed["games"].as_array().unwrap().len(), 1);
    assert!(listed["games"][0]["copy"].is_null());
    let mut key = listed["games"][0]["sourceKey"].clone();
    let mut project = call(root, "open", json!({"sourceKey":key}));
    assert_eq!(
        project["book"]["translations"]["en"]
            .as_object()
            .unwrap()
            .len(),
        863
    );
    let art = images(root, &project);
    assert_eq!(art.len(), 6);
    let mut expected = project["book"].take();
    expected["translations"]["en"]["Двор сотника"] = "The Captain's Court".into();
    for i in 1..=2 {
        let mut payload = json!({"sourceKey":key,"book":expected});
        payload["book"]["translation_review"] = json!({"Двор сотника":"Двор"});
        let check = call(root, "check", payload.clone());
        assert_eq!(check["ok"], true);
        assert_eq!(scan(root).unwrap().len(), 2 + i);
        let published = call(root, "publish", payload);
        assert_eq!(published["size"], check["size"]);
        assert_eq!(published["copy"], i);
        assert_ne!(published["id"], expected["id"]);
        expected["id"] = published["id"].clone();
        let listed = call(root, "list", json!({}));
        let copy = listed["games"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == expected["id"])
            .unwrap();
        assert_eq!(copy["copy"], i);
        assert_eq!(copy["title"], expected["title"]);
        key = copy["sourceKey"].clone();
        let reopened = call(root, "open", json!({"sourceKey":key}));
        assert_eq!(reopened["book"], expected);
        assert_eq!(images(root, &reopened), art);
        let shelf = scan(root).unwrap();
        assert_eq!(
            shelf.iter().find(|a| a.id == game.id).unwrap().status,
            status
        );
        assert_eq!(
            shelf
                .iter()
                .find(|a| expected["id"] == a.id)
                .unwrap()
                .status,
            Status::Fresh
        );
        assert_eq!(game.resume().unwrap().status(), status);
        assert_eq!(saves(), prior);
        assert_eq!(fs::read(games.join("original.fquest")).unwrap(), bytes);
    }
}

#[test]
fn new_game_without_source_preserves_bitmap_and_target_language() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut new = call(root, "new", json!({"language":"en"}));
    assert_eq!(new["sourceKey"], Value::Null);
    assert_eq!(new["book"]["title"], "Night Crossing");
    let art = images(root, &new);
    assert_eq!(art.len(), 1);
    new["book"]["translations"] = json!({"ru":{"Riverbank":"У реки"}});
    let reply = call(
        root,
        "publish",
        json!({"book":new["book"],"sourceKey":null}),
    );
    assert!(reply["id"].is_string());
    let mut shelf = scan(root).unwrap();
    assert_eq!(shelf.len(), 1);
    shelf[0].set_language("ru").unwrap();
    assert_eq!(
        shelf[0].start(0, 1).unwrap().view.mud.unwrap().room,
        "У реки"
    );
    let key = call(root, "list", json!({}))["games"][0]["sourceKey"].clone();
    let opened = call(root, "open", json!({"sourceKey":key}));
    assert_eq!(images(root, &opened), art);
    let old = root.join("games").join(format!("{}.fquest", shelf[0].id));
    fs::rename(old, root.join("games/renamed.fquest")).unwrap();
    for op in ["publish", "art", "open"] {
        assert!(
            web::handle(
                root,
                op,
                &serde_json::to_vec(&json!({"book":new["book"],"id":"pier","sourceKey":key}))
                    .unwrap()
            )
            .is_err()
        );
    }
    assert_eq!(scan(root).unwrap().len(), 1);
}

#[test]
fn only_valid_bounded_requests_can_publish() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(web::handle(root, "list", &vec![b' '; web::MAX_BODY + 1]).is_err());
    assert!(web::handle(root, "open", br#"{"sourceKey":"../game"}"#).is_err());
    assert!(web::handle(root, "open", br#"{"path":"file"}"#).is_err());
    assert!(web::handle(root, "art", br#"{"id":"../pier"}"#).is_err());
    assert!(web::handle(root, "save", b"{}").is_err());
    let reject = |request: Value| {
        assert!(web::handle(root, "publish", &serde_json::to_vec(&request).unwrap()).is_err())
    };
    let mut project = call(root, "new", json!({"language":"ru"}));
    let mut book = project["book"].take();
    for (k, v) in [("id", json!("renamed")), ("revision", json!(2))] {
        let mut changed = book.clone();
        changed[k] = v;
        reject(json!({"book":changed}));
    }
    book["title"] = "Её «игра» { \" } , ], [".into();
    assert_eq!(call(root, "check", json!({"book":book}))["ok"], true);
    reject(json!({"book":book,"path":"copy.fquest"}));
    reject(json!({"book":book,"sourceKey":"0000000000000000"}));
    for translations in [
        json!({"en":{"a":3}}),
        json!({"en":{},"ru":{}}),
        json!({"xx":{"a":"b"}}),
    ] {
        book["translations"] = translations;
        reject(json!({"book":book}));
    }
    book.as_object_mut().unwrap().remove("translations");
    book["cover"] = "missing".into();
    reject(json!({"book":book}));
    let depth = format!("{{\"book\":{}0{}}}", "[".repeat(24), "]".repeat(24));
    assert!(
        web::handle(root, "publish", depth.as_bytes())
            .unwrap_err()
            .to_string()
            .contains("complexity")
    );
    let huge = json!({"book":vec![0;20000]});
    assert!(
        web::handle(root, "publish", &serde_json::to_vec(&huge).unwrap())
            .unwrap_err()
            .to_string()
            .contains("complexity")
    );
    assert!(scan(root).unwrap().is_empty());
}

#[test]
fn kazakh_original_and_two_translations_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut draft = call(root, "new", json!({"language":"kk"}));
    assert_eq!(draft["book"]["source_language"], "kk");
    let original = draft["book"]["title"].as_str().unwrap().to_owned();
    assert_eq!(original, "Түнгі өткел");
    draft["book"]["translations"] = json!({"ru":{original.clone():"Ночная переправа"},"en":{original.clone():"Night crossing"}});
    call(root, "publish", json!({"book":draft["book"]}));
    let key = call(root, "list", json!({}))["games"][0]["sourceKey"].clone();
    let project = call(root, "open", json!({"sourceKey":key}));
    assert_eq!(
        project["book"]["translations"]["ru"][&original],
        "Ночная переправа"
    );
    assert_eq!(
        project["book"]["translations"]["en"][&original],
        "Night crossing"
    );
    assert_eq!(project["book"]["source_language"], "kk");
}
