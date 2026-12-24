//! The scene files that are built into the app

use crate::contracts::demo::DemoScenario;
use crate::contracts::ipc::AppError;
use crate::errors;

/// Only the scene the first screen opens. The others join with the player, which needs all of them.
const FILES: [(&str, &str); 1] = [("normal", include_str!("../../../docs/stage1/demo/normal.json"))];

pub fn all() -> Result<Vec<DemoScenario>, AppError> {
    FILES.iter().map(|(id, json)| read(id, json)).collect()
}

pub fn find(id: &str) -> Result<DemoScenario, AppError> {
    let (id, json) = FILES.iter().find(|(name, _)| *name == id).ok_or_else(errors::not_found)?;
    read(id, json)
}

fn read(id: &str, json: &str) -> Result<DemoScenario, AppError> {
    serde_json::from_str(json).map_err(|error| {
        log::error!("could not read the demo {id}: {error}");
        errors::internal()
    })
}
