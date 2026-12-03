use greybel_bundler::{AssetBundle, AssetError, AssetFile, BundleLayout, BundleModule};
use greybel_documents::Uri;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_test_support::future::poll_ready_output;

const MODULE: &str = "src/assets-bundle.src";

fn create_assets(files: &[(&str, String)]) -> AssetBundle {
    AssetBundle {
        ingame_folder: "/root/assets".to_owned(),
        files: files
            .iter()
            .map(|(path, content)| AssetFile {
                source: Uri::memory(&format!("/project/{path}")),
                path: (*path).to_owned(),
                content: content.clone(),
            })
            .collect(),
    }
}

fn apply(
    assets: &AssetBundle,
    provider: &MemoryProvider,
) -> Result<(AssetBundle, BundleModule), AssetError> {
    let layout = BundleLayout {
        module: MODULE.to_owned(),
    };

    poll_ready_output(layout.apply(assets, &Uri::memory("/project"), provider))
}

#[test]
fn should_fill_bundle_files_in_path_order_without_splitting_an_asset() {
    let assets = create_assets(&[
        ("maps/b.txt", "b".repeat(100_000)),
        ("maps/a.txt", "a".repeat(50_000)),
        ("maps/c.txt", "\u{1F600}".repeat(30_000)),
    ]);
    let (bundle, module) = apply(&assets, &MemoryProvider::new()).expect("bundles");
    let lengths: Vec<(String, usize)> = bundle
        .files
        .iter()
        .map(|file| (file.path.clone(), file.content.encode_utf16().count()))
        .collect();

    assert_eq!(
        lengths,
        [
            (".greybel-bundle.1".to_owned(), 150_000),
            (".greybel-bundle.2".to_owned(), 60_000)
        ]
    );
    assert!(module.content.starts_with(BundleLayout::MARK));
    assert!(
        module
            .content
            .contains("\t\"maps/a.txt\": [0, 0, 50000],\n")
    );
    assert!(
        module
            .content
            .contains("\t\"maps/b.txt\": [0, 50000, 100000],\n")
    );
    assert!(
        module
            .content
            .contains("\t\"maps/c.txt\": [1, 0, 60000],\n")
    );
    assert!(
        module
            .content
            .contains("\t#envar ASSET_FOLDER + \".greybel-bundle.2\",\n")
    );
    assert!(!module.is_current);
}

#[test]
fn should_refuse_to_replace_a_module_without_the_mark() {
    let mut provider = MemoryProvider::new();

    provider.insert("/project/src/assets-bundle.src", "print 1");

    assert_eq!(
        apply(&create_assets(&[("a.txt", "a".to_owned())]), &provider),
        Err(AssetError::UnmarkedModule(MODULE.to_owned()))
    );
}

#[test]
fn should_refuse_an_asset_named_like_a_bundle_file() {
    assert_eq!(
        apply(
            &create_assets(&[(".greybel-bundle.1", "a".to_owned())]),
            &MemoryProvider::new()
        ),
        Err(AssetError::ReservedBundleName(
            ".greybel-bundle.1".to_owned()
        ))
    );
}

#[test]
fn should_report_a_module_with_the_generated_content_as_current() {
    let assets = create_assets(&[("a.txt", "a".to_owned())]);
    let (_, module) = apply(&assets, &MemoryProvider::new()).expect("bundles");
    let mut provider = MemoryProvider::new();

    provider.insert("/project/src/assets-bundle.src", &module.content);

    assert!(apply(&assets, &provider).expect("bundles").1.is_current);
}
