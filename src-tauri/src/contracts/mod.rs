//! 공통 데이터 형식의 원본. `docs/stage1/contracts`의 TypeScript와 JSON Schema를 여기서 만들어 낸다.
//!
//! 타입을 고쳤으면 `npm run contracts`로 파일을 다시 만든다. 파일과 어긋나면 `cargo test`가 실패한다.
//! 화면이 아직 쓰지 않는 타입도 있다. 3~5단계의 화면, 수집기, 규칙 엔진이 쓸 약속이다.

pub mod collectors;
pub mod common;
pub mod demo;
pub mod ingest;
pub mod ipc;
pub mod life;
pub mod registry;
pub mod rules;
pub mod screen;

#[cfg(test)]
pub mod commands;
#[cfg(test)]
mod export;
#[cfg(test)]
mod tests;

/// 값이 하나뿐인 칸(`type: "metric"`, `schemaVersion: 1`). 다른 값이 오면 읽지 않는다.
macro_rules! literal {
    ($(#[$doc:meta])* $name:ident, $ty:ty, $value:literal, $ts:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $name;

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                $value.serialize(serializer)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let found = <$ty as serde::Deserialize>::deserialize(deserializer)?;
                if found == $value {
                    Ok(Self)
                } else {
                    Err(serde::de::Error::custom(format!("{found} 대신 {}이어야 한다", $value)))
                }
            }
        }

        impl ts_rs::TS for $name {
            type WithoutGenerics = Self;
            type OptionInnerType = Self;
            fn name(_: &ts_rs::Config) -> String {
                $ts.to_owned()
            }
            fn inline(_: &ts_rs::Config) -> String {
                $ts.to_owned()
            }
        }

        impl schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }
            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({ "enum": [$value] })
            }
        }
    };
}
pub(crate) use literal;

literal!(
    /// 지금 쓰는 형식의 판
    SchemaVersion,
    u32,
    1,
    "1"
);
