pub mod avatars;
use crate::settings::Settings;
use serde::Serialize;
use std::{
    collections::{HashSet, VecDeque},
    sync::Mutex,
};
use tokio::sync::watch;
#[derive(Clone, Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub avatar: String,
    pub author_channel_id: Option<String>,
    pub display_name: String,
    pub text: String,
    pub published_at: String,
    pub r#type: String,
}
#[derive(Clone, Serialize, Default)]
pub struct Feed {
    pub messages: VecDeque<Message>,
    pub demo: bool,
}
#[derive(Clone, Serialize)]
pub struct Video {
    pub id: String,
    pub title: String,
}
#[derive(Clone, Serialize, Default)]
pub struct View {
    pub settings: Settings,
    pub status: String,
    pub detail: String,
    pub choices: Vec<Video>,
    pub feed: Feed,
    pub locked: bool,
    pub visible: bool,
    pub broadcast: bool,
    pub url: String,
}
#[derive(Default)]
pub struct Session {
    pub avatars: avatars::Avatars,
    pub target: Option<(String, String)>,
    pub view: View,
    pub generation: u64,
    pub job: Option<tauri::async_runtime::JoinHandle<()>>,
    seen: HashSet<String>,
    order: VecDeque<String>,
}
pub struct Shared(pub Mutex<Session>, pub watch::Sender<View>);
impl Shared {
    pub fn change(&self, f: impl FnOnce(&mut Session)) {
        let mut s = self.0.lock().unwrap();
        f(&mut s);
        self.1.send_replace(s.view.clone());
    }
    pub fn update(&self, g: u64, f: impl FnOnce(&mut Session)) {
        self.change(|s| {
            if s.generation == g {
                f(s)
            }
        })
    }
}
impl Session {
    pub fn status(&mut self, status: &str, detail: &str) {
        self.view.status = status.into();
        self.view.detail = detail.into();
    }
    pub fn reset(&mut self) {
        self.target = None;
        self.generation += 1;
        if let Some(job) = self.job.take() {
            job.abort()
        }
        self.view.feed = Feed::default();
        self.view.choices.clear();
        self.seen.clear();
        self.order.clear();
        self.status("idle", "");
    }
    pub fn push(&mut self, mut m: Message) {
        if !self.seen.insert(m.id.clone()) {
            return;
        }
        m.avatar = self.avatars.assign(m.author_channel_id.as_deref(), &m.id);
        self.order.push_back(m.id.clone());
        if self.order.len() > 2000 {
            self.seen.remove(&self.order.pop_front().unwrap());
        }
        self.view.feed.messages.push_back(m);
        self.trim();
    }
    pub fn trim(&mut self) {
        while self.view.feed.messages.len() > self.view.settings.limit {
            self.view.feed.messages.pop_front();
        }
    }
}
// Sample channel IDs cover each avatar once through the production hash.
const VIEWERS: [(&str, &str); 12] = [
    ("RakaGG", "preview-0"),
    ("Nisa", "preview-1"),
    ("SemutKecil", "preview-2"),
    ("Yuki", "preview-3"),
    ("Zee", "preview-4"),
    ("Bagas", "preview-5"),
    ("Luna", "preview-6"),
    ("Om Kumbang", "preview-7"),
    ("Kiki", "preview-8"),
    ("Dimas", "preview-9"),
    ("Lala", "preview-18"),
    ("Bimo", "preview-19"),
];
pub async fn demo(app: tauri::AppHandle, g: u64, burst: bool) {
    use tauri::Manager;

    let lines = [
        "Halo dari Bandung!",
        "Gas terus bang 🔥",
        "Suara game udah pas",
        "こんにちは！",
        "مرحبا بالعالم",
        "Waduh, tipis banget 😅",
        "Coba jalur kiri pas belokan kedua, terus ambil koin sebelum masuk terowongan biar bisa ngejar lagi.",
        "GG!",
        "<b>Ini teks biasa</b>",
        "Lalatnya tengil banget 🤣",
        "Dikit lagi bang!",
        "Finish juga 🏁",
    ];
    for (i, line) in lines.iter().enumerate() {
        if !burst {
            tokio::time::sleep(std::time::Duration::from_millis(650)).await;
        }
        app.state::<Shared>().update(g, |s| {
            s.push(Message {
                id: i.to_string(),
                display_name: VIEWERS[i].0.into(),
                author_channel_id: Some(VIEWERS[i].1.into()),
                text: line.to_string(),
                r#type: "textMessageEvent".into(),
                ..Default::default()
            })
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_covers_pack() {
        let mut s = Session::default();
        let mut seen = HashSet::new();
        for (name, channel) in VIEWERS {
            s.push(Message {
                id: channel.into(),
                display_name: name.into(),
                author_channel_id: Some(channel.into()),
                ..Default::default()
            });
            let id = s.view.feed.messages.back().unwrap().avatar.clone();
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../src/assets/insects/{id}.png"))
                .is_file());
            assert!(seen.insert(id));
        }
    }
    #[test]
    fn limits_and_replay() {
        for n in [5, 10] {
            let mut s = Session::default();
            s.view.settings.limit = n;
            for i in (0..12).chain(0..12) {
                s.push(Message {
                    id: i.to_string(),
                    ..Default::default()
                })
            }
            assert_eq!(s.view.feed.messages.len(), n);
            assert_eq!(s.view.feed.messages[0].id, (12 - n).to_string());
            s.reset();
            assert!(s.view.feed.messages.is_empty());
        }
    }
}
