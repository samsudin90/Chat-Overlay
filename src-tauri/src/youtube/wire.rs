// Minimal wire projection of Google's stream_list.proto.
// https://developers.google.com/youtube/data/live/streaming-live-chat
use prost::Message;
#[derive(Clone, Message)]
pub struct Request {
    #[prost(string, tag = "1")]
    pub chat: String,
    #[prost(string, tag = "99")]
    pub token: String,
    #[prost(string, repeated, tag = "100")]
    pub parts: Vec<String>,
}
#[derive(Clone, Message)]
pub struct Page {
    #[prost(string, tag = "2")]
    pub offline: String,
    #[prost(string, tag = "100602")]
    pub token: String,
    #[prost(message, repeated, tag = "1007")]
    pub items: Vec<Item>,
}
#[derive(Clone, Message)]
pub struct Item {
    #[prost(string, tag = "101")]
    pub id: String,
    #[prost(message, optional, tag = "2")]
    pub snippet: Option<Snippet>,
    #[prost(message, optional, tag = "3")]
    pub author: Option<Author>,
}
#[derive(Clone, Message)]
pub struct Snippet {
    #[prost(int32, tag = "1")]
    pub kind: i32,
    #[prost(string, tag = "4")]
    pub time: String,
    #[prost(string, tag = "16")]
    pub text: String,
    #[prost(string, optional, tag = "301")]
    pub channel: Option<String>,
    #[prost(message, optional, tag = "19")]
    pub details: Option<Text>,
}
#[derive(Clone, Message)]
pub struct Text {
    #[prost(string, tag = "1")]
    pub body: String,
}
#[derive(Clone, Message)]
pub struct Author {
    #[prost(string, optional, tag = "10101")]
    pub channel: Option<String>,
    #[prost(string, tag = "103")]
    pub name: String,
}
