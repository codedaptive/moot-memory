//! Whether a room's topics are current: `RoomTopicStore::is_current`,
//! `RoomTopicStore::needs_rebuild` and `RoomTopicStore::owed_rooms`.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::{RoomTopicDocument, RoomTopicStore};

impl RoomTopicStore {
    pub fn is_current(&self, room_id: &str, membership_revision: &str) -> Result<bool, String> {
        let model = Self::model_id(room_id)?;
        Ok(self.load(&model, self.serving(&model)?)?.is_some_and(|(basis, _)| basis.membership_revision == membership_revision))
    }
    pub fn needs_rebuild(&self, room_id: &str, current_documents: &[RoomTopicDocument]) -> Result<bool, String> {
        let model = Self::model_id(room_id)?;
        let Some((old, _)) = self.load(&model, self.serving(&model)?)? else { return Ok(current_documents.len() >= 3); };
        let live: HashMap<_, _> = current_documents.iter().map(|r| (&r.id, r)).collect();
        if old.members.iter().any(|m| live.get(&m.id).is_some_and(|r| r.chest_id != m.chest_id || r.revision != m.revision || r.digest != m.digest)) { return Ok(true); }
        let previous: HashSet<_> = old.members.iter().map(|m| &m.id).collect();
        let current: HashSet<_> = live.keys().copied().collect();
        Ok(previous.symmetric_difference(&current).count() * 10 >= old.members.len().max(1))
    }

    pub fn owed_rooms(&self, rooms: &BTreeMap<String, String>) -> Result<Vec<String>, String> {
        rooms.iter().filter_map(|(room, revision)| match self.is_current(room, revision) {
            Ok(true) => None, Ok(false) => Some(Ok(room.clone())), Err(error) => Some(Err(error)),
        }).collect()
    }
}
