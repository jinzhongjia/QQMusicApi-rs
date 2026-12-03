//! Top list models.

use serde::Serialize;
use serde_json::Value;

use super::base::Song;
use crate::FromJson;
use crate::pagination::PageItems;

/// Preview song of a top list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct TopPreviewSong {
    /// Rank.
    pub rank: i64,
    /// Rank type.
    #[json(alias = "rankType")]
    pub rank_type: i64,
    /// Rank value.
    #[json(alias = "rankValue")]
    pub rank_value: String,
    /// Song id.
    #[json(alias = "songId")]
    pub id: i64,
    /// Title.
    #[json(alias = "title")]
    pub name: String,
    /// Singer name.
    #[json(alias = "singerName")]
    pub singer_name: String,
    /// Singer mid.
    #[json(alias = "singerMid")]
    pub singer_mid: String,
    /// Album mid.
    #[json(alias = "albumMid")]
    pub album_mid: String,
    /// Cover.
    pub cover: String,
    /// MV id.
    #[json(alias = "mvid")]
    pub mv_id: i64,
}

/// Rank movement of a [`TopPreviewSong`] relative to the previous chart period.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TopRankMovement {
    /// Moved up by `delta` positions (from `previous_rank`).
    Up {
        /// Number of places gained.
        delta: i64,
        /// Previous rank (`rank + delta`).
        previous_rank: i64,
    },
    /// Moved down by `delta` positions (from `previous_rank`).
    Down {
        /// Number of places lost.
        delta: i64,
        /// Previous rank (`(rank - delta).max(1)`).
        previous_rank: i64,
    },
    /// Stayed at the same rank.
    Unchanged {
        /// Current and previous rank.
        rank: i64,
    },
    /// Newly entered the chart.
    New,
    /// Growth percentage (e.g. soaring chart `rankType == 6`; `"45%"` -> `0.45`).
    Growth {
        /// Growth ratio as a fraction (e.g. `0.45` for `"45%"`).
        ratio: f64,
    },
}

impl TopRankMovement {
    /// Previous rank when known (`0` for [`Self::New`], `None` for [`Self::Growth`]).
    pub fn previous_rank(self) -> Option<i64> {
        match self {
            Self::Up { previous_rank, .. } | Self::Down { previous_rank, .. } => Some(previous_rank),
            Self::Unchanged { rank } => Some(rank),
            Self::New => Some(0),
            Self::Growth { .. } => None,
        }
    }

    /// Growth ratio when this is a [`Self::Growth`] movement.
    pub fn growth_ratio(self) -> Option<f64> {
        match self {
            Self::Growth { ratio } => Some(ratio),
            _ => None,
        }
    }
}

impl TopPreviewSong {
    /// Decode [`Self::rank_type`] and [`Self::rank_value`] into a structured rank movement.
    pub fn movement(&self) -> Option<TopRankMovement> {
        let raw = self.rank_value.trim();
        match self.rank_type {
            1 => {
                let delta = raw.parse::<i64>().unwrap_or(0);
                if delta > 0 {
                    Some(TopRankMovement::Up { delta, previous_rank: self.rank + delta })
                } else {
                    Some(TopRankMovement::Unchanged { rank: self.rank })
                }
            }
            2 => {
                let delta = raw.parse::<i64>().unwrap_or(0);
                if delta > 0 {
                    Some(TopRankMovement::Down { delta, previous_rank: (self.rank - delta).max(1) })
                } else {
                    Some(TopRankMovement::Unchanged { rank: self.rank })
                }
            }
            3 => Some(TopRankMovement::Unchanged { rank: self.rank }),
            4 => Some(TopRankMovement::New),
            6 => {
                raw.trim_end_matches('%').parse::<f64>().ok().map(|pct| TopRankMovement::Growth { ratio: pct / 100.0 })
            }
            _ => None,
        }
    }
}

/// Top list summary.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct TopSummary {
    /// Id.
    #[json(alias = "topId")]
    pub id: i64,
    /// Name.
    #[json(alias = "title")]
    pub name: String,
    /// Detailed title.
    #[json(alias = "titleDetail")]
    pub title_detail: String,
    /// Sub title.
    #[json(alias = "titleSub")]
    pub title_sub: String,
    /// Introduction.
    pub intro: String,
    /// Period.
    pub period: String,
    /// Update time.
    #[json(alias = "updateTime")]
    pub update_time: String,
    /// Listen count.
    #[json(alias = "listenNum")]
    pub listen_num: i64,
    /// Total songs.
    #[json(alias = "totalNum")]
    pub total_num: i64,
    /// Preview songs.
    #[json(alias = "song")]
    pub songs: Vec<TopPreviewSong>,
    /// Front picture.
    #[json(alias = "frontPicUrl")]
    pub front_pic_url: String,
    /// Head picture.
    #[json(alias = "headPicUrl")]
    pub head_pic_url: String,
    /// H5 URL.
    #[json(alias = "h5JumpUrl")]
    pub h5_jump_url: String,
    /// Special scheme.
    #[json(alias = "specialScheme")]
    pub special_scheme: String,
}

/// Top list group.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct TopCategory {
    /// Group id.
    #[json(alias = "groupId")]
    pub id: i64,
    /// Group name.
    #[json(alias = "groupName")]
    pub name: String,
    /// Top lists.
    pub toplist: Vec<TopSummary>,
}

/// `get_category` response.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct TopCategoryResponse {
    /// Groups.
    pub group: Vec<TopCategory>,
}

/// `get_detail` response.
#[derive(Debug, Clone, Default, PartialEq, Serialize, FromJson)]
#[json(default)]
pub struct TopDetailResponse {
    /// Summary.
    #[json(alias = "data")]
    pub info: TopSummary,
    /// Songs.
    #[json(alias = "songInfoList")]
    pub songs: Vec<Song>,
    /// Song tags.
    #[json(alias = "songTagInfoList")]
    pub song_tags: Vec<Value>,
    /// Extra info.
    #[json(alias = "extInfoList")]
    pub ext_info_list: Vec<Value>,
    /// Index info.
    #[json(alias = "indexInfoList")]
    pub index_info_list: Vec<Value>,
}

impl PageItems for TopDetailResponse {
    type Item = Song;
    fn into_items(self) -> Vec<Song> {
        self.songs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::from_value;
    use serde_json::json;

    #[test]
    fn top_models() {
        let cat: TopCategoryResponse = from_value(&json!({
            "group": [{"groupId": 0, "groupName": "巅峰榜", "toplist": [{"topId": 4, "title": "流行指数", "song": [{"rank": 1, "songId": 9, "title": "t"}]}]}]
        }))
        .unwrap();
        let top = &cat.group[0].toplist[0];
        assert_eq!((top.id, top.name.as_str(), top.songs[0].id), (4, "流行指数", 9));
        let detail: TopDetailResponse = from_value(&json!({"data": {"topId": 4, "totalNum": 100}, "songInfoList": [{"id": 1, "mid": "m"}], "songTagInfoList": null})).unwrap();
        assert_eq!(detail.info.total_num, 100);
        assert!(detail.song_tags.is_empty());
        assert_eq!(detail.into_items().len(), 1);

        let up = TopPreviewSong { rank: 3, rank_type: 1, rank_value: "5".into(), ..Default::default() };
        assert_eq!(up.movement(), Some(TopRankMovement::Up { delta: 5, previous_rank: 8 }));
        assert_eq!(up.movement().unwrap().previous_rank(), Some(8));

        let down = TopPreviewSong { rank: 7, rank_type: 2, rank_value: "2".into(), ..Default::default() };
        assert_eq!(down.movement(), Some(TopRankMovement::Down { delta: 2, previous_rank: 5 }));

        let same = TopPreviewSong { rank: 1, rank_type: 3, ..Default::default() };
        assert_eq!(same.movement(), Some(TopRankMovement::Unchanged { rank: 1 }));

        let fresh = TopPreviewSong { rank: 10, rank_type: 4, ..Default::default() };
        assert_eq!(fresh.movement(), Some(TopRankMovement::New));
        assert_eq!(fresh.movement().unwrap().previous_rank(), Some(0));

        let growth = TopPreviewSong { rank: 2, rank_type: 6, rank_value: "125%".into(), ..Default::default() };
        assert_eq!(growth.movement().unwrap().growth_ratio(), Some(1.25));
    }
}
