use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};

// IDs match the PNG stems in src/assets/insects. Keep existing IDs on upgrades.
const IDS: &[&str] = &["fly"];
#[derive(Default)]
pub struct Avatars {
    assigned: HashMap<u64, String>,
    file: Option<PathBuf>,
}
impl Avatars {
    pub fn load(dir: PathBuf) -> Self {
        let file = dir.join("avatars.tsv");
        let assigned = fs::read_to_string(&file)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let (hash, id) = line.split_once('\t')?;
                IDS.contains(&id)
                    .then_some((hash.parse().ok()?, id.to_string()))
            })
            .collect();
        Self {
            assigned,
            file: Some(file),
        }
    }
    pub fn assign(&mut self, channel: Option<&str>) -> String {
        let Some(channel) = channel else {
            return "fly".into();
        };
        // Stable FNV-1a, independent of the display name.
        let hash = channel.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x100000001b3)
        });
        self.assigned
            .entry(hash)
            .or_insert_with(|| {
                let id = IDS[hash as usize % IDS.len()];
                if let Some(path) = &self.file {
                    if let Some(dir) = path.parent() {
                        let _ = fs::create_dir_all(dir);
                    }
                    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                        let _ = writeln!(f, "{hash}\t{id}");
                    }
                }
                id.to_owned()
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previous_assignment_wins() {
        let mut a = Avatars::default();
        assert_eq!(a.assign(Some("channel")), "fly");
        *a.assigned.values_mut().next().unwrap() = "prior".into();
        assert_eq!(a.assign(Some("channel")), "prior");
        assert_eq!(a.assign(None), "fly");
    }
}
