//! The scene files that are built into the app

use crate::contracts::demo::DemoScenario;
use crate::contracts::ipc::AppError;
use crate::errors;

macro_rules! files {
    ($($id:literal),* $(,)?) => { [$(($id, include_str!(concat!("../../../docs/stage1/demo/", $id, ".json")))),*] };
}

/// In the order the picker shows them. A test compares the list with the folder.
const FILES: [(&str, &str); 9] =
    files!["normal", "deploy-regression", "duplicate-requests", "open-table", "pause-risk", "traffic-surge", "few-requests", "lost-connection", "recording",];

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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::*;

    #[test]
    fn the_app_has_exactly_the_scenes_of_the_folder() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/stage1/demo");
        let files: BTreeSet<String> = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        let own: BTreeSet<String> = FILES.iter().map(|(id, _)| format!("{id}.json")).collect();
        assert_eq!(own, files);
        assert_eq!(own.len(), FILES.len(), "a scene is listed twice");
        for (id, json) in FILES {
            assert_eq!(read(id, json).unwrap().id, id);
        }
    }
}
