use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use odmo_application::game::{PortalDefinition, PortalRepository};
use odmo_persistence::JsonRepository;

#[tokio::test]
async fn configured_mapportal_json_resolves_known_portal() {
    let Some(_configured_path) = std::env::var_os("ODMO_MAPPORTAL_JSON") else {
        eprintln!("skipped: set ODMO_MAPPORTAL_JSON to the extracted mapportal.json");
        return;
    };

    let (repository, directory) = temporary_repository();
    let result = repository.portal_by_id(4001).await;
    drop(repository);
    let _ = fs::remove_dir_all(directory);

    assert_eq!(
        result.expect("portal repository query succeeds"),
        Some(PortalDefinition {
            id: 4001,
            is_local: false,
            destination_map_id: 105,
            destination_x: 10992,
            destination_y: 18702,
        })
    );
}

#[tokio::test]
async fn demo_portal_catalog_remains_available_without_path() {
    if std::env::var_os("ODMO_MAPPORTAL_JSON").is_some() {
        eprintln!("skipped: unset ODMO_MAPPORTAL_JSON to verify demo fallback");
        return;
    }

    let (repository, directory) = temporary_repository();
    let result = repository.portal_by_id(10001).await;
    drop(repository);
    let _ = fs::remove_dir_all(directory);

    assert_eq!(
        result.expect("portal repository query succeeds"),
        Some(PortalDefinition {
            id: 10001,
            is_local: false,
            destination_map_id: 102,
            destination_x: 32615,
            destination_y: 14930,
        })
    );
}

fn temporary_repository() -> (JsonRepository, std::path::PathBuf) {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "odmo-mapportal-integration-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).expect("temporary directory is created");
    let repository = JsonRepository::open_or_create(directory.join("world.json"))
        .expect("temporary repository opens");
    (repository, directory)
}
