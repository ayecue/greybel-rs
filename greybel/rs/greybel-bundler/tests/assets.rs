use greybel_bundler::{AssetBundle, AssetFile, AssetRecord};
use greybel_documents::Uri;

fn create_bundle(files: &[(&str, &str)]) -> AssetBundle {
    AssetBundle {
        ingame_folder: "/root/assets".to_owned(),
        files: files
            .iter()
            .map(|(path, content)| AssetFile {
                source: Uri::parse(&format!("file:///project/{path}")).expect("a file URI"),
                path: (*path).to_owned(),
                content: (*content).to_owned(),
            })
            .collect(),
    }
}

#[test]
fn should_write_every_asset_without_a_record() {
    let bundle = create_bundle(&[("maps/e1m1.txt", "#..#"), ("pal.txt", "ff0000")]);
    let upload = bundle.plan_upload(None);

    assert_eq!(upload.writes.len(), 2);
    assert!(upload.deletions.is_empty());
    assert!(!upload.is_record_current);
    assert_eq!(
        upload.describe(),
        "Assets: 2 written, 0 unchanged, 0 deleted."
    );
}

#[test]
fn should_write_changed_assets_and_delete_removed_ones() {
    let previous = create_bundle(&[
        ("maps/e1m1.txt", "#..#"),
        ("old.txt", "x"),
        ("pal.txt", "ff0000"),
    ])
    .plan_upload(None)
    .record;
    let record = AssetRecord::parse(&previous.format()).expect("the record format");
    let bundle = create_bundle(&[("maps/e1m1.txt", "#.##"), ("pal.txt", "ff0000")]);
    let upload = bundle.plan_upload(Some(&record));
    let writes: Vec<&str> = upload
        .writes
        .iter()
        .map(|file| file.path.as_str())
        .collect();

    assert_eq!(record, previous);
    assert_eq!(writes, ["maps/e1m1.txt"]);
    assert_eq!(upload.deletions, ["old.txt"]);
    assert_eq!(
        upload.describe(),
        "Assets: 1 written, 1 unchanged, 1 deleted."
    );
}

#[test]
fn should_skip_a_folder_whose_record_is_current() {
    let bundle = create_bundle(&[("pal.txt", "ff0000")]);
    let record = bundle.plan_upload(None).record;
    let upload = bundle.plan_upload(Some(&record));

    assert!(upload.is_record_current);
    assert!(upload.writes.is_empty());
}

#[test]
fn should_refuse_a_record_in_another_format() {
    assert_eq!(AssetRecord::parse("greybel-assets 2\n0 pal.txt"), None);
    assert_eq!(AssetRecord::parse("hello"), None);
}
