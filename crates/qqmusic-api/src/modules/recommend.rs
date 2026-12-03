//! Recommendation APIs.

use serde_json::{Value, json};

use crate::credential::Credential;
use crate::models::recommend::{
    GetRecommendPlaylistResponse, GuessRecommendResponse, RadarRecommendResponse, RecommendFeedCardResponse,
    RecommendNewSongResponse, RecommendSonglistResponse,
};
use crate::models::songlist::GetSonglistDetailResponse;
use crate::modules::songlist::DAILY_RECOMMEND_DIRID;
use crate::pagination::{CursorStrategy, FnStrategy, PageStrategy, Paged};
use crate::request::CgiRequest;
use crate::versioning::Platform;

/// Options of [`RecommendApi::get_guess_recommend_with`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuessRecommendOptions {
    /// Radio id (`99` = "Guess you like").
    pub id: i64,
    /// Number of tracks requested.
    pub num: i64,
    /// Optional `from` parameter.
    pub from: Option<i64>,
    /// Optional `scene` parameter.
    pub scene: Option<i64>,
    /// Whether this is the first batch of the session (`firstplay`).
    pub firstplay: Option<bool>,
    /// Optional radio scene / pool id passed under `ext.scene_id`.
    pub scene_id: Option<String>,
    /// Optional history / seed song ids.
    pub song_ids: Option<Vec<i64>>,
}

impl Default for GuessRecommendOptions {
    fn default() -> Self {
        Self {
            id: 99,
            num: 5,
            from: Some(0),
            scene: Some(0),
            firstplay: None,
            scene_id: None,
            song_ids: Some(Vec::new()),
        }
    }
}

impl GuessRecommendOptions {
    /// First-play batch (`{"id": 99, "firstplay": 1, "num": num}`).
    pub fn first_play(num: i64) -> Self {
        Self { id: 99, num, from: None, scene: None, firstplay: Some(true), scene_id: None, song_ids: None }
    }

    /// Pool / scene radio batch (`{"id": 99, "num": 5, "ext": {"scene_id": scene_id}}`).
    pub fn with_scene_id(scene_id: impl Into<String>) -> Self {
        Self {
            id: 99,
            num: 5,
            from: None,
            scene: None,
            firstplay: None,
            scene_id: Some(scene_id.into()),
            song_ids: None,
        }
    }
}

api_module! {
    /// Recommendation APIs.
    RecommendApi
}

impl RecommendApi {
    /// Home feed (continuation pagination with shelf de-duplication).
    pub fn get_home_feed(
        &self,
        page: i64,
        direction: i64,
        s_num: i64,
        v_cache: Vec<String>,
    ) -> Paged<RecommendFeedCardResponse> {
        Paged::new(
            self.cgi(
                "music.recommend.RecommendFeed",
                "get_recommend_feed",
                json!({"direction": direction, "page": page, "s_num": s_num, "v_cache": v_cache}),
            ),
            FnStrategy(|params: &Value, r: &RecommendFeedCardResponse| {
                if r.shelves.is_empty() {
                    return None;
                }
                let mut seen: Vec<String> = params["v_cache"]
                    .as_array()
                    .map(|items| {
                        items.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).collect()
                    })
                    .unwrap_or_default();
                for shelf in &r.shelves {
                    let id = shelf.id.to_string();
                    if !seen.contains(&id) {
                        seen.push(id);
                    }
                }
                let mut next = params.clone();
                next["direction"] = json!(1);
                next["page"] = json!(params["page"].as_i64().unwrap_or(1) + 1);
                next["s_num"] = json!(params["s_num"].as_i64().unwrap_or(0) + r.shelves.len() as i64);
                next["v_cache"] = json!(seen);
                Some(next)
            }),
        )
    }

    /// "Guess you like" radio.
    pub fn get_guess_recommend(&self, credential: Option<Credential>) -> CgiRequest<GuessRecommendResponse> {
        self.get_guess_recommend_with(GuessRecommendOptions::default(), credential)
    }

    /// "Guess you like" radio with custom options (supports `firstplay`, `num`, and `ext.scene_id`).
    pub fn get_guess_recommend_with(
        &self,
        options: GuessRecommendOptions,
        credential: Option<Credential>,
    ) -> CgiRequest<GuessRecommendResponse> {
        let mut param = json!({"id": options.id, "num": options.num});
        if let Some(from) = options.from {
            param["from"] = json!(from);
        }
        if let Some(scene) = options.scene {
            param["scene"] = json!(scene);
        }
        if let Some(firstplay) = options.firstplay {
            param["firstplay"] = json!(firstplay);
        }
        if let Some(scene_id) = options.scene_id {
            param["ext"] = json!({"scene_id": scene_id});
        }
        if let Some(song_ids) = options.song_ids {
            param["song_ids"] = json!(song_ids);
        }
        self.cgi("music.radioProxy.MbTrackRadioSvr", "get_radio_track", param).credential_opt(credential)
    }

    /// Radar recommendations (page pagination).
    pub fn get_radar_recommend(&self, page: i64) -> Paged<RadarRecommendResponse> {
        Paged::new(
            self.cgi(
                "music.recommend.TrackRelationServer",
                "GetRadarSong",
                json!({"Page": page, "ReqType": 0, "FavSongs": [], "EntranceSongs": []}),
            ),
            PageStrategy::new("Page").start_page(page).has_more(|r: &RadarRecommendResponse| Some(r.has_more)),
        )
    }

    /// Recommended playlists (cursor pagination).
    pub fn get_recommend_songlist(&self, page: i64, num: i64) -> Paged<RecommendSonglistResponse> {
        Paged::new(
            self.cgi(
                "music.playlist.PlaylistSquare",
                "GetRecommendFeed",
                json!({"From": num * (page - 1), "Size": num}),
            ),
            CursorStrategy::new("From", |r: &RecommendSonglistResponse| Some(json!(r.from_limit)))
                .has_more(|r: &RecommendSonglistResponse| Some(r.has_more)),
        )
    }

    /// Fallback recommended playlists (`music.srfDissInfo.RecommendPlaylist :: GetRecommendPlaylist`).
    ///
    /// Pass `last_dissid = 0` for the first batch; subsequent calls can pass the
    /// last playlist's `id` to fetch more.
    pub fn get_recommend_playlist(
        &self,
        last_dissid: i64,
        songtype: i64,
        scene: i64,
    ) -> CgiRequest<GetRecommendPlaylistResponse> {
        self.cgi(
            "music.srfDissInfo.RecommendPlaylist",
            "GetRecommendPlaylist",
            json!({"uin": 0, "lastDissid": last_dissid, "songtype": songtype, "scene": scene}),
        )
        .platform(Platform::Web)
    }

    /// New songs of a type (upstream default 5).
    pub fn get_recommend_newsong(&self, song_type: i64) -> CgiRequest<RecommendNewSongResponse> {
        self.cgi("newsong.NewSongServer", "get_new_song_info", json!({"type": song_type}))
    }

    /// Daily recommended songs for the logged-in user (`dirid = 202`).
    pub fn get_daily_songs(&self, credential: Option<Credential>) -> CgiRequest<GetSonglistDetailResponse> {
        self.client.songlist().get_ai_diss_info(DAILY_RECOMMEND_DIRID, credential)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    #[tokio::test]
    async fn home_feed_continuation() {
        let (client, mock) = mock_client();
        push_cgi(&mock, json!({"v_shelf": [{"id": 1}, {"id": 2}]}));
        push_cgi(&mock, json!({"v_shelf": [{"id": 2}, {"id": 3}]}));
        push_cgi(&mock, json!({"v_shelf": []}));
        let shelves = client.recommend().get_home_feed(1, 0, 0, vec!["9".into()]).collect_items(None).await.unwrap();
        assert_eq!(shelves.len(), 4);
        let req = last_req0(&mock);
        assert_eq!(req["param"]["page"], 3);
        assert_eq!(req["param"]["direction"], 1);
        assert_eq!(req["param"]["s_num"], 4);
        assert_eq!(req["param"]["v_cache"], json!(["9", "1", "2", "3"]));
    }

    #[tokio::test]
    async fn other_recommendations() {
        let (client, mock) = mock_client();
        push_cgi(&mock, json!({"tracks": [{"id": 1, "mid": "a"}]}));
        assert_eq!(client.recommend().get_guess_recommend(None).await.unwrap().songs.len(), 1);
        assert_eq!(last_req0(&mock)["param"]["id"], 99);
        assert_eq!(last_req0(&mock)["param"], json!({"id": 99, "num": 5, "from": 0, "scene": 0, "song_ids": []}));

        push_cgi(&mock, json!({"tracks": [{"id": 2, "mid": "b"}]}));
        client.recommend().get_guess_recommend_with(GuessRecommendOptions::first_play(15), None).await.unwrap();
        assert_eq!(last_req0(&mock)["param"], json!({"id": 99, "num": 15, "firstplay": 1}));

        push_cgi(&mock, json!({"tracks": [{"id": 3, "mid": "c"}]}));
        client
            .recommend()
            .get_guess_recommend_with(GuessRecommendOptions::with_scene_id("pool_1"), None)
            .await
            .unwrap();
        assert_eq!(last_req0(&mock)["param"], json!({"id": 99, "num": 5, "ext": {"scene_id": "pool_1"}}));

        push_cgi(&mock, json!({"HasMore": true, "VecSongs": [{"Track": {"id": 1, "mid": "a"}}]}));
        push_cgi(&mock, json!({"HasMore": false, "VecSongs": [{"Track": {"id": 2, "mid": "b"}}]}));
        let songs = client.recommend().get_radar_recommend(1).collect_items(None).await.unwrap();
        assert_eq!(songs.len(), 2);
        assert_eq!(last_req0(&mock)["param"]["Page"], 2);

        push_cgi(&mock, json!({"HasMore": true, "FromLimit": 25, "List": [{"Playlist": {"basic": {"tid": 1}}}]}));
        push_cgi(&mock, json!({"HasMore": false, "FromLimit": 50, "List": []}));
        let lists = client.recommend().get_recommend_songlist(1, 25).collect_items(None).await.unwrap();
        assert_eq!(lists.len(), 1);
        assert_eq!(last_req0(&mock)["param"]["From"], 25);

        push_cgi(&mock, json!({"type": 5}));
        client.recommend().get_recommend_newsong(5).await.unwrap();
        assert_eq!(last_req0(&mock)["param"], json!({"type": 5}));

        push_cgi(&mock, json!({"v_playlist": [{"tid": 88, "title": "发现", "cover": "https://img/88.jpg"}]}));
        let rec_pl = client.recommend().get_recommend_playlist(0, 1, 0).await.unwrap();
        assert_eq!(rec_pl.songlists[0].id, 88);
        let body = last_body(&mock);
        assert_eq!(body["comm"]["platform"], "yqq.json");
        assert_eq!(body["req_0"]["module"], "music.srfDissInfo.RecommendPlaylist");
        assert_eq!(body["req_0"]["method"], "GetRecommendPlaylist");
        assert_eq!(body["req_0"]["param"], json!({"uin": 0, "lastDissid": 0, "songtype": 1, "scene": 0}));

        let (authed, authed_mock) = logged_in_client();
        push_cgi(&authed_mock, json!({"songlist": [{"id": 9, "mid": "daily"}]}));
        let daily = authed.recommend().get_daily_songs(None).await.unwrap();
        assert_eq!(daily.songs[0].mid, "daily");
        let req = last_req0(&authed_mock);
        assert_eq!(req["module"], "music.srfDissInfo.aiDissInfo");
        assert_eq!(req["method"], "uniform_get_Dissinfo");
        assert_eq!(req["param"], json!({"dirid": 202, "optype": 3, "tag": 1, "userinfo": 0, "pic_dpi": 300}));
    }
}
