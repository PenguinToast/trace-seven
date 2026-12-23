//! Exercise all faces in the delivered card books. Reboot uses generated
//! English scans while the other books use the checkout's object store.
use super::*;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
struct Printing {
    id: String,
    code: String,
    art: String,
    faces: Vec<Face>,
}

#[derive(Deserialize)]
struct Face {
    art: String,
}

#[test]
#[ignore = "requires built browser and checkout media"]
fn each_playable_face_resolves_to_a_local_object_or_its_exact_reboot_printing() {
    let book = |file: &str| fs::read(root().join("data").join(file)).unwrap();
    let enabled: HashSet<String> = serde_json::from_slice(&book("historicalRules.json")).unwrap();
    let objects = root().parent().unwrap().join("library/art/objects");
    for file in ["cards.json", "historicalCards.json", "rebootCards.json"] {
        let cards: Vec<Printing> = serde_json::from_slice(&book(file)).unwrap();
        for print in cards {
            if file == "historicalCards.json" && !enabled.contains(&print.id) {
                continue;
            }
            let faces = std::iter::once(&print.art).chain(print.faces.iter().map(|f| &f.art));
            for (index, art) in faces.enumerate() {
                if file == "rebootCards.json" {
                    let suffix = if index == 0 {
                        String::new()
                    } else {
                        format!("/{index}")
                    };
                    assert_eq!(
                        *art,
                        format!("/historical/en/{}{suffix}.svg", print.code),
                        "{}",
                        print.id
                    );
                } else {
                    let relative = art
                        .strip_prefix("/art/objects/")
                        .unwrap_or_else(|| panic!("{} {art}", print.id));
                    assert!(
                        objects.join(relative).is_file(),
                        "{} {index} {art}",
                        print.id
                    );
                }
            }
        }
    }
}
