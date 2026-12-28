//! Making the sentences of the home screen. The words themselves stand in docs/stage1/locales.

use crate::contracts::common::{Message, MessageParam, NodeId};
use crate::rules::seconds;

pub type Param = (&'static str, MessageParam);

pub fn plain(key: &str) -> Message {
    Message::new(key)
}

pub fn with(key: &str, params: impl IntoIterator<Item = Param>) -> Message {
    Message { key: key.to_owned(), params: Some(params.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()) }
}

pub fn count(number: f64) -> MessageParam {
    MessageParam::Count(number)
}

#[expect(clippy::cast_precision_loss, reason = "a number of places or problems")]
pub fn how_many(number: usize) -> MessageParam {
    MessageParam::Count(number as f64)
}

pub fn lasting(millis: i64) -> MessageParam {
    MessageParam::Duration(seconds(millis))
}

pub fn node(id: &str) -> Param {
    ("node", MessageParam::Node(NodeId(id.to_owned())))
}
