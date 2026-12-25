//! 설정 읽고 쓰기. 사용자가 바꾼 것만 적는다. 그래야 기본값을 바꿨을 때 고른 적 없는 사람에게도 새 기본값이 간다.

use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Store, StoreError};

/// 설정 하나에 적힌 것
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored<T> {
    Never,
    /// 적혀 있지만 이 판은 읽을 수 없다. 앱 로그에 이름이 남는다.
    Unclear,
    Value(T),
}

impl Store {
    /// 적힌 적이 없거나 읽을 수 없는 값이면 None. 둘을 갈라야 하면 `stored`를 쓴다.
    pub fn setting<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, StoreError> {
        Ok(match self.stored(name)? {
            Stored::Value(value) => Some(value),
            Stored::Never | Stored::Unclear => None,
        })
    }

    pub fn stored<T: DeserializeOwned>(&self, name: &str) -> Result<Stored<T>, StoreError> {
        const FIND: &str = "SELECT value_json FROM setting WHERE name = ?1";
        // 글이 아닌 것이 적혀 있어도 다른 설정까지 읽지 못하게 되지는 않는다.
        let read = |row: &Row<'_>| Ok(row.get_ref(0)?.as_str().ok().map(ToOwned::to_owned));
        let Some(text) = self.with(|connection| Ok(connection.query_row(FIND, [name], read).optional()?))? else { return Ok(Stored::Never) };
        if let Some(value) = text.and_then(|text| serde_json::from_str(&text).ok()) {
            return Ok(Stored::Value(value));
        }
        log::warn!("the stored setting {name} can't be understood");
        Ok(Stored::Unclear)
    }

    /// 모두 적히거나 하나도 적히지 않는다.
    pub fn save_settings(&self, values: &[(&str, serde_json::Value)]) -> Result<(), StoreError> {
        self.with(|connection| {
            let transaction = connection.transaction()?;
            for (name, value) in values {
                transaction.execute(
                    "INSERT INTO setting (name, value_json) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET value_json = excluded.value_json",
                    params![name, value.to_string()],
                )?;
            }
            Ok(transaction.commit()?)
        })
    }

    pub fn save_setting<T: Serialize>(&self, name: &str, value: &T) -> Result<(), StoreError> {
        let value = serde_json::to_value(value).map_err(|error| StoreError::Other(error.to_string()))?;
        self.save_settings(&[(name, value)])
    }
}
