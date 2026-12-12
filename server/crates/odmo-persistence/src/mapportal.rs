use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{Arc, OnceLock},
};

use anyhow::Context;
use odmo_application::game::PortalDefinition;
use odmo_types::{DEFAULT_START_MAP_ID, DEFAULT_START_X, DEFAULT_START_Y};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MapPortalMap {
    map_id: i32,
    portal_count: usize,
    portals: Vec<MapPortalRecord>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MapPortalRecord {
    portal_id: i32,
    #[serde(rename = "SrcMapId")]
    src_map_id: i32,
    dest_map_id: i32,
    dest_target_x: i32,
    dest_target_y: i32,
}

static PORTAL_DEFINITIONS: OnceLock<Result<Arc<HashMap<i32, PortalDefinition>>, String>> =
    OnceLock::new();

pub(crate) fn get_portal_definitions() -> anyhow::Result<Arc<HashMap<i32, PortalDefinition>>> {
    let cached = PORTAL_DEFINITIONS.get_or_init(|| {
        let definitions = match std::env::var_os("ODMO_MAPPORTAL_JSON") {
            Some(path) => load_portal_definitions(Path::new(&path)),
            None => Ok(demo_portal_definitions()),
        };
        definitions
            .map(Arc::new)
            .map_err(|error| format!("{error:#}"))
    });

    cached
        .as_ref()
        .map(Arc::clone)
        .map_err(|error| anyhow::anyhow!(error.clone()))
}

/// Portal from the external `ODMO_MAPPORTAL_JSON` catalog, when one is configured.
/// `Ok(None)` without the variable lets the repository use its own portal table.
pub(crate) fn configured_portal(portal_id: i32) -> anyhow::Result<Option<Option<PortalDefinition>>> {
    if std::env::var_os("ODMO_MAPPORTAL_JSON").is_none() {
        return Ok(None);
    }
    Ok(Some(get_portal_definitions()?.get(&portal_id).cloned()))
}

fn load_portal_definitions(path: &Path) -> anyhow::Result<HashMap<i32, PortalDefinition>> {
    let payload = fs::read(path)
        .with_context(|| format!("failed to read mapportal catalog {}", path.display()))?;
    parse_mapportal_json(&payload)
        .with_context(|| format!("invalid mapportal catalog {}", path.display()))
}

fn parse_mapportal_json(payload: &[u8]) -> anyhow::Result<HashMap<i32, PortalDefinition>> {
    let maps: Vec<MapPortalMap> =
        serde_json::from_slice(payload).context("failed to parse mapportal JSON")?;
    anyhow::ensure!(!maps.is_empty(), "mapportal catalog is empty");

    let mut definitions = HashMap::new();
    for map in maps {
        anyhow::ensure!(
            map.portal_count == map.portals.len(),
            "map {} declares {} portals but contains {}",
            map.map_id,
            map.portal_count,
            map.portals.len()
        );

        for portal in map.portals {
            let destination_map_id = i16::try_from(portal.dest_map_id).with_context(|| {
                format!(
                    "portal {} has out-of-range destination map {}",
                    portal.portal_id, portal.dest_map_id
                )
            })?;
            let definition = PortalDefinition {
                id: portal.portal_id,
                is_local: false,
                destination_map_id,
                destination_x: portal.dest_target_x,
                destination_y: portal.dest_target_y,
            };
            anyhow::ensure!(
                definitions.insert(portal.portal_id, definition).is_none(),
                "duplicate PortalId {} (source map {})",
                portal.portal_id,
                portal.src_map_id
            );
        }
    }

    anyhow::ensure!(!definitions.is_empty(), "mapportal catalog has no portals");
    Ok(definitions)
}

fn demo_portal_definitions() -> HashMap<i32, PortalDefinition> {
    vec![
        PortalDefinition {
            id: 10001,
            is_local: false,
            destination_map_id: 102,
            destination_x: 32615,
            destination_y: 14930,
        },
        PortalDefinition {
            id: 10002,
            is_local: false,
            destination_map_id: 3,
            destination_x: 18086,
            destination_y: 18874,
        },
        PortalDefinition {
            id: 20001,
            is_local: false,
            destination_map_id: DEFAULT_START_MAP_ID,
            destination_x: DEFAULT_START_X,
            destination_y: DEFAULT_START_Y,
        },
        PortalDefinition {
            id: 20002,
            is_local: false,
            destination_map_id: DEFAULT_START_MAP_ID,
            destination_x: DEFAULT_START_X,
            destination_y: DEFAULT_START_Y,
        },
    ]
    .into_iter()
    .map(|portal| (portal.id, portal))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapportal_parser_maps_known_portal_fields() {
        let payload = portal_catalog_json(1, PORTAL_4001_JSON);
        let catalog = parse_mapportal_json(payload.as_bytes()).expect("catalog parses");

        assert_eq!(
            catalog.get(&4001),
            Some(&PortalDefinition {
                id: 4001,
                is_local: false,
                destination_map_id: 105,
                destination_x: 10992,
                destination_y: 18702,
            })
        );
    }

    #[test]
    fn mapportal_parser_rejects_mismatched_portal_count() {
        let payload = portal_catalog_json(2, PORTAL_4001_JSON);
        let result = parse_mapportal_json(payload.as_bytes());

        assert!(result.is_err(), "declared PortalCount mismatch is rejected");
    }

    #[test]
    fn mapportal_parser_rejects_duplicate_portal_ids() {
        let portals = format!("{PORTAL_4001_JSON},{PORTAL_4001_JSON}");
        let payload = portal_catalog_json(2, &portals);
        let result = parse_mapportal_json(payload.as_bytes());

        assert!(result.is_err(), "duplicate PortalId values are rejected");
    }

    #[test]
    fn configured_mapportal_json_has_862_portals_when_path_is_set() {
        let Some(configured_path) = std::env::var_os("ODMO_MAPPORTAL_JSON") else {
            return;
        };

        let catalog = load_portal_definitions(Path::new(&configured_path))
            .expect("configured portal catalog loads");
        assert_eq!(catalog.len(), 862);
        assert_eq!(
            catalog.get(&4001),
            Some(&PortalDefinition {
                id: 4001,
                is_local: false,
                destination_map_id: 105,
                destination_x: 10992,
                destination_y: 18702,
            })
        );
    }

    const PORTAL_4001_JSON: &str = r#"{
        "PortalId": 4001,
        "PortalTypeId": 4001,
        "FieldB": 0,
        "SrcMapId": 4,
        "SrcTargetX": 11957,
        "SrcTargetY": 11879,
        "SrcRadius": 8000,
        "DestMapId": 105,
        "DestTargetX": 10992,
        "DestTargetY": 18702,
        "DestRadius": 1000,
        "PortalType": 0,
        "UniqueObjectId": 10115,
        "PortalKindIndex": 0,
        "ViewTargetX": 0,
        "ViewTargetY": 0
    }"#;

    fn portal_catalog_json(portal_count: usize, portals: &str) -> String {
        format!(r#"[{{"MapId":4,"PortalCount":{portal_count},"Portals":[{portals}]}}]"#)
    }
}
