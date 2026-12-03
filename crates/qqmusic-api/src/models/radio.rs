//! Radio models.

use std::collections::HashSet;

use serde::Serialize;

use super::base::Song;
use crate::FromJson;

/// Single radio channel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct RadioItem {
    /// Radio id.
    #[json(alias("id", "radioId"))]
    pub id: i64,
    /// Radio title.
    #[json(alias("title", "name"))]
    pub title: String,
    /// Cover URL.
    #[json(alias("pic_url", "picurl", "cover"))]
    pub pic_url: String,
    /// Listen count.
    #[json(alias("listenNum", "listen_num"))]
    pub listen_num: i64,
    /// Human-readable listen description (e.g. `"1.2万人在收听"`).
    #[json(alias("listenDesc", "listen_desc"))]
    pub listen_desc: String,
    /// Description.
    pub desc: String,
    /// Radio type.
    pub r#type: i64,
}

/// Group of radio channels.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct RadioGroup {
    /// Group id.
    pub id: i64,
    /// Group name.
    #[json(alias("title", "name"))]
    pub name: String,
    /// Group type.
    pub group_type: i64,
    /// Channels in this group.
    #[json(alias = "list")]
    pub items: Vec<RadioItem>,
}

/// `RadioApi::get_list` response (`pf.radiosvr :: GetRadiolist`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct GetRadioListResponse {
    /// Radio groups.
    #[json(alias = "radio_list")]
    pub groups: Vec<RadioGroup>,
}

impl GetRadioListResponse {
    /// Flatten all valid radio channels (`id > 0`, non-empty `title`), deduplicated by `id`.
    pub fn items(&self) -> Vec<&RadioItem> {
        let mut seen = HashSet::new();
        self.groups
            .iter()
            .flat_map(|group| group.items.iter())
            .filter(|item| item.id > 0 && !item.title.is_empty() && seen.insert(item.id))
            .collect()
    }
}

/// `RadioApi::get_songs` response (`pf.radiosvr :: GetRadiosonglist`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct GetRadioSongsResponse {
    /// Tracks returned for the radio channel.
    #[json(alias("track_list", "tracks"))]
    pub songs: Vec<Song>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::from_value;
    use serde_json::json;

    #[test]
    fn radio_models() {
        let list: GetRadioListResponse = from_value(&json!({
            "radio_list": [
                {
                    "id": 48,
                    "title": "热门",
                    "group_type": 10023,
                    "list": [
                        {"id": 99, "title": "猜你喜欢", "pic_url": "https://img/99.jpg", "listenNum": 100, "listenDesc": "100人在收听"},
                        {"id": 0, "title": "skip"}
                    ]
                },
                {
                    "id": 2,
                    "name": "场景",
                    "list": [
                        {"id": 99, "title": "重复"},
                        {"id": 101, "title": "安静", "pic_url": "https://img/101.jpg"}
                    ]
                }
            ]
        }))
        .unwrap();
        assert_eq!(list.groups.len(), 2);
        assert_eq!((list.groups[0].name.as_str(), list.groups[0].group_type), ("热门", 10023));
        let ids: Vec<i64> = list.items().into_iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![99, 101]);
        assert_eq!(list.groups[0].items[0].listen_num, 100);
        assert_eq!(list.groups[0].items[0].listen_desc, "100人在收听");

        let songs: GetRadioSongsResponse =
            from_value(&json!({"track_list": [{"id": 1, "mid": "m1", "name": "Song"}]})).unwrap();
        assert_eq!(songs.songs.len(), 1);
        assert_eq!(songs.songs[0].mid, "m1");
    }
}
