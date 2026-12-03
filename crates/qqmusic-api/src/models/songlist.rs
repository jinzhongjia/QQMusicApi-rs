//! Playlist models.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;

use super::base::{Song, SongList};
use super::recommend::RecommendSonglistItem;
use crate::FromJson;
use crate::pagination::PageItems;

/// Playlist creator.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct SonglistCreator {
    /// Creator uin.
    pub musicid: i64,
    /// Nickname.
    pub nick: String,
    /// Avatar.
    pub headurl: String,
    /// Encrypted uin.
    pub encrypt_uin: String,
}

/// Tag attached to a playlist.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct SonglistTag {
    /// Tag id.
    pub id: i64,
    /// Tag name.
    pub name: String,
}

/// Playlist info.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct SonglistInfo {
    /// Playlist.
    #[json(flatten)]
    #[serde(flatten)]
    pub songlist: SongList,
    /// Creator.
    pub creator: SonglistCreator,
    /// Secondary cover URL.
    pub picurl2: String,
    /// Visibility flag (`1` public, `2` private).
    #[json(alias("dir_show", "dirShow"))]
    pub dir_show: i64,
    /// Playlist tags.
    #[json(alias = "tag")]
    pub tags: Vec<SonglistTag>,
}

fn normalize_songlist_detail(value: &mut Value) {
    let Some(map) = value.as_object_mut() else {
        return;
    };
    if let Some(items) = map.get_mut("songlist").and_then(Value::as_array_mut) {
        for item in items.iter_mut() {
            let unwrapped = item
                .as_object()
                .filter(|obj| !obj.contains_key("mid") && !obj.contains_key("id"))
                .and_then(|obj| obj.get("track_info"))
                .filter(|v| v.is_object())
                .cloned();
            if let Some(track) = unwrapped {
                *item = track;
            }
        }
    }
}

/// `get_detail` response.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default, preprocess = "normalize_songlist_detail")]
pub struct GetSonglistDetailResponse {
    /// Code.
    pub code: i64,
    /// Sub code.
    pub subcode: i64,
    /// Message.
    pub msg: String,
    /// Info.
    #[json(alias = "dirinfo")]
    pub info: SonglistInfo,
    /// Number of songs in this page.
    #[json(alias = "songlist_size")]
    pub size: i64,
    /// Songs.
    #[json(alias = "songlist")]
    pub songs: Vec<Song>,
    /// Total songs.
    #[json(alias = "total_song_num")]
    pub total: i64,
    /// Has more.
    pub hasmore: i64,
}

impl PageItems for GetSonglistDetailResponse {
    type Item = Song;
    fn into_items(self) -> Vec<Song> {
        self.songs
    }
}

/// `create` / `delete` response.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct CreateDeleteSonglistResp {
    /// Return code.
    #[json(alias = "retCode")]
    pub ret_code: i64,
    /// Playlist id.
    #[json(path = "$.result.tid")]
    pub id: i64,
    /// Dir id.
    #[json(path = "$.result.dirId")]
    pub dirid: i64,
    /// Name.
    #[json(path = "$.result.dirName")]
    pub name: String,
}

/// Single playlist category entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct SonglistCategory {
    /// Category id.
    #[json(alias = "item_id")]
    pub id: i64,
    /// Category name.
    #[json(alias = "item_name")]
    pub name: String,
    /// Category description.
    #[json(alias = "item_desc")]
    pub desc: String,
    /// New marker.
    #[json(alias = "item_new")]
    pub is_new: i64,
    /// Share flag.
    #[json(alias = "item_share")]
    pub share: i64,
}

/// Group of playlist categories (e.g. language, genre, mood).
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct SonglistCategoryGroup {
    /// Group id.
    pub group_id: i64,
    /// Group display name.
    pub group_name: String,
    /// Categories in this group.
    pub items: Vec<SonglistCategory>,
}

/// `get_categories` response (`music.web_category_svr :: get_hot_category`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct GetSonglistCategoriesResponse {
    /// Category groups.
    #[json(alias = "category")]
    pub groups: Vec<SonglistCategoryGroup>,
}

impl GetSonglistCategoriesResponse {
    /// Flatten all valid categories (`id > 0`, non-empty `name`), deduplicated by `id`.
    pub fn items(&self) -> Vec<&SonglistCategory> {
        let mut seen = HashSet::new();
        self.groups
            .iter()
            .flat_map(|group| group.items.iter())
            .filter(|item| item.id > 0 && !item.name.is_empty() && seen.insert(item.id))
            .collect()
    }
}

/// `get_by_category` response (`music.playlist.PlayListCategory :: get_category_content`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct GetCategorySonglistsResponse {
    /// Return code (`0` = ok).
    pub retcode: i64,
    /// Total playlists in this category.
    #[json(path = "$.content.total_cnt")]
    pub total: i64,
    /// Playlists in this page.
    #[json(path = "$.content.v_item[*].basic")]
    pub songlists: Vec<RecommendSonglistItem>,
}

impl PageItems for GetCategorySonglistsResponse {
    type Item = RecommendSonglistItem;
    fn into_items(self) -> Vec<RecommendSonglistItem> {
        self.songlists
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::from_value;
    use serde_json::json;

    #[test]
    fn songlist_models() {
        let detail: GetSonglistDetailResponse = from_value(&json!({
            "dirinfo": {
                "id": 7, "title": "t", "picurl2": "p2", "dir_show": 2,
                "tag": [{"id": 11, "name": "流行"}],
                "creator": {"musicid": 1, "nick": "n"}
            },
            "songlist_size": 1,
            "songlist": [{"id": 1, "mid": "a"}],
            "total_song_num": 9,
            "hasmore": 1
        }))
        .unwrap();
        assert_eq!(detail.info.songlist.id, 7);
        assert_eq!(detail.info.picurl2, "p2");
        assert_eq!(detail.info.dir_show, 2);
        assert_eq!(detail.info.tags, vec![SonglistTag { id: 11, name: "流行".into() }]);
        assert_eq!(detail.info.creator.nick, "n");
        assert_eq!((detail.size, detail.total, detail.hasmore), (1, 9, 1));
        assert_eq!(detail.into_items()[0].mid, "a");
        let created: CreateDeleteSonglistResp =
            from_value(&json!({"retCode": 0, "result": {"tid": 5, "dirId": 3, "dirName": "x"}})).unwrap();
        assert_eq!((created.id, created.dirid, created.name.as_str()), (5, 3, "x"));

        let cats: GetSonglistCategoriesResponse = from_value(&json!({
            "category": [
                {"group_id": 1, "group_name": "语种", "items": [{"item_id": 165, "item_name": "国语"}, {"item_id": 0, "item_name": "skip"}]},
                {"group_id": 2, "group_name": "热门", "items": [{"item_id": 165, "item_name": "dup"}, {"item_id": 167, "item_name": "英语"}]}
            ]
        }))
        .unwrap();
        assert_eq!(cats.groups.len(), 2);
        let flat: Vec<i64> = cats.items().into_iter().map(|c| c.id).collect();
        assert_eq!(flat, vec![165, 167]);

        let by_cat: GetCategorySonglistsResponse = from_value(&json!({
            "retcode": 0,
            "content": {
                "total_cnt": 50,
                "v_item": [{"basic": {"tid": 9, "title": "华语精选", "cover": {"big_url": "https://img/9.jpg"}}}]
            }
        }))
        .unwrap();
        assert_eq!(by_cat.total, 50);
        let items = by_cat.into_items();
        assert_eq!((items[0].id, items[0].picurl.as_str()), (9, "https://img/9.jpg"));

        let wrapped: GetSonglistDetailResponse = from_value(&json!({
            "songlist": [{"track_info": {"id": 42, "mid": "m42", "name": "稻香"}}]
        }))
        .unwrap();
        assert_eq!(wrapped.songs.len(), 1);
        assert_eq!((wrapped.songs[0].id, wrapped.songs[0].mid.as_str()), (42, "m42"));
    }
}
