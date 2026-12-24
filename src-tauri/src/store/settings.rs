//! 설정 읽고 쓰기. 사용자가 바꾼 것만 적는다. 그래야 기본값을 바꿨을 때 고른 적 없는 사람에게도 새 기본값이 간다.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Store, StoreError};

impl Store {
    /// 적힌 적이 없거나, 옛 판에서 적어 지금은 읽을 수 없는 값이면 None
    pub fn setting<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, StoreError> {
        let text: Option<String> =
            self.with(|connection| Ok(connection.query_row("SELECT value_json FROM setting WHERE name = ?1", [name], |row| row.get(0)).optional()?))?;
        Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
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
