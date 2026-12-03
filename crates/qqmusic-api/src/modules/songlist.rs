//! Playlist APIs.

use serde_json::{Value, json};

use crate::credential::Credential;
use crate::error::Result;
use crate::models::base::FavStatusResponse;
use crate::models::songlist::{
    CreateDeleteSonglistResp, GetCategorySonglistsResponse, GetSonglistCategoriesResponse, GetSonglistDetailResponse,
    SonglistInfo,
};
use crate::pagination::{OffsetStrategy, PageStrategy, Paged};
use crate::request::CgiRequest;
use crate::versioning::Platform;

/// Dir id of the "I like" playlist.
pub const LIKE_DIRID: i64 = 201;

/// Dir id of the "Daily Recommendations" playlist (`uniform_get_Dissinfo`).
pub const DAILY_RECOMMEND_DIRID: i64 = 202;

/// Default bitmask for [`SonglistApi::edit`] updating name, description, covers, tags, and visibility.
pub const EDIT_SONGLIST_MASK_ALL: i64 = 95;

/// Error code returned when the songs are already (not) in the playlist.
const NOOP_CODE: i64 = 80092;

/// Outcome of a playlist write ([`SonglistApi::add_songs_outcome`], [`SonglistApi::del_songs_outcome`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SonglistWrite {
    /// The playlist was modified.
    Changed,
    /// Nothing to do: the songs already are (not) in the playlist.
    Unchanged,
    /// The server answered with this non-zero `retCode`; the playlist state is unknown.
    Rejected(i64),
}

impl SonglistWrite {
    /// Whether the playlist is now known to be in the requested state.
    pub fn is_confirmed(self) -> bool {
        !matches!(self, Self::Rejected(_))
    }
}

/// Options of [`SonglistApi::get_detail_with`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SonglistDetailOptions {
    /// Dir id.
    pub dirid: i64,
    /// Songs per page.
    pub num: i64,
    /// Page (1 based).
    pub page: i64,
    /// Only return songs.
    pub onlysong: bool,
    /// Include tags.
    pub tag: bool,
    /// Include creator info.
    pub userinfo: bool,
}

impl Default for SonglistDetailOptions {
    fn default() -> Self {
        Self { dirid: 0, num: 10, page: 1, onlysong: false, tag: true, userinfo: true }
    }
}

/// Parameters of [`SonglistApi::edit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditSonglistParams {
    /// Directory id (`dirId`) of the owned playlist.
    pub dirid: i64,
    /// New title (`dirNewName`).
    pub name: String,
    /// New description (`dirNewDesc`).
    pub desc: String,
    /// Primary cover URL (`dirNewPicUrl`).
    pub pic_url: String,
    /// Secondary cover URL (`dirNewPicUrl2`).
    pub pic_url2: String,
    /// Playlist tag ids (`dirNewtaglist`, comma-separated).
    pub tags: Vec<i64>,
    /// Visibility (`dirShow`: `1` public, `2` private).
    pub dir_show: i64,
    /// Field update bitmask (`mask`, default [`EDIT_SONGLIST_MASK_ALL`] = `95`).
    pub mask: i64,
}

impl EditSonglistParams {
    /// Create edit parameters starting from the playlist's current metadata.
    pub fn from_info(info: &SonglistInfo) -> Self {
        Self {
            dirid: info.songlist.dirid,
            name: info.songlist.title.clone(),
            desc: info.songlist.desc.clone(),
            pic_url: info.songlist.picurl.clone(),
            pic_url2: info.picurl2.clone(),
            tags: info.tags.iter().map(|t| t.id).filter(|&id| id > 0).collect(),
            dir_show: if info.dir_show == 0 { 1 } else { info.dir_show },
            mask: EDIT_SONGLIST_MASK_ALL,
        }
    }

    /// Set the playlist title.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Set the playlist description.
    #[must_use]
    pub fn with_desc(mut self, desc: impl Into<String>) -> Self {
        self.desc = desc.into();
        self
    }

    /// Set the primary cover URL.
    #[must_use]
    pub fn with_pic_url(mut self, url: impl Into<String>) -> Self {
        self.pic_url = url.into();
        self
    }

    /// Set the secondary cover URL.
    #[must_use]
    pub fn with_pic_url2(mut self, url: impl Into<String>) -> Self {
        self.pic_url2 = url.into();
        self
    }

    /// Set the playlist tag ids.
    #[must_use]
    pub fn with_tags(mut self, tags: Vec<i64>) -> Self {
        self.tags = tags;
        self
    }

    /// Toggle private (`dirShow = 2`) vs public (`dirShow = 1`) visibility.
    #[must_use]
    pub fn with_private(mut self, is_private: bool) -> Self {
        self.dir_show = if is_private { 2 } else { 1 };
        self
    }

    /// Override the field bitmask (`mask`).
    #[must_use]
    pub fn with_mask(mut self, mask: i64) -> Self {
        self.mask = mask;
        self
    }
}

/// Convert a song type from read APIs (`Song.type`) into the one write APIs expect.
fn write_type(song_type: i64) -> i64 {
    match song_type {
        0 | 1 => 0,
        5 | 111..=113 => song_type,
        _ => 1,
    }
}

fn song_pairs(songs: &[(i64, i64)]) -> Vec<Value> {
    songs.iter().map(|(id, ty)| json!({"songId": id, "songType": write_type(*ty)})).collect()
}

fn oper_param(dirid: i64, songs: &[(i64, i64)], tid: i64) -> Value {
    json!({
        "dirId": dirid,
        "tid": tid,
        "bFmtUtf8": true,
        "v_songInfo": song_pairs(songs),
    })
}

api_module! {
    /// Playlist APIs.
    SonglistApi
}

impl SonglistApi {
    /// Playlist detail (offset pagination over songs).
    pub fn get_detail(&self, songlist_id: i64) -> Paged<GetSonglistDetailResponse> {
        self.get_detail_with(songlist_id, SonglistDetailOptions::default())
    }

    /// Playlist detail with options.
    pub fn get_detail_with(
        &self,
        songlist_id: i64,
        options: SonglistDetailOptions,
    ) -> Paged<GetSonglistDetailResponse> {
        Paged::new(
            self.cgi(
                "music.srfDissInfo.DissInfo",
                "CgiGetDiss",
                json!({
                    "disstid": songlist_id,
                    "dirid": options.dirid,
                    "tag": options.tag,
                    "song_begin": options.num * (options.page - 1),
                    "song_num": options.num,
                    "userinfo": options.userinfo,
                    "orderlist": true,
                    "onlysonglist": options.onlysong,
                }),
            ),
            OffsetStrategy::with_size_key("song_begin", "song_num")
                .has_more(|r: &GetSonglistDetailResponse| Some(r.hasmore != 0))
                .total(|r: &GetSonglistDetailResponse| Some(r.total))
                .count(|r: &GetSonglistDetailResponse| Some(r.songs.len() as i64)),
        )
    }

    /// Fallback web playlist detail (`music.playlist.PlayListDataServer :: GetPlaylistDetail`).
    ///
    /// Paginates via offset (`song_begin`, `song_num`).
    pub fn get_playlist_detail(
        &self,
        songlist_id: i64,
        uin: i64,
        begin: i64,
        num: i64,
        credential: Option<Credential>,
    ) -> Paged<GetSonglistDetailResponse> {
        Paged::new(
            self.cgi(
                "music.playlist.PlayListDataServer",
                "GetPlaylistDetail",
                json!({"id": songlist_id, "uin": uin, "song_begin": begin, "song_num": num}),
            )
            .platform(Platform::Web)
            .credential_opt(credential),
            OffsetStrategy::with_size_key("song_begin", "song_num")
                .has_more(|r: &GetSonglistDetailResponse| (r.hasmore != 0).then_some(true))
                .total(|r: &GetSonglistDetailResponse| (r.total > 0).then_some(r.total))
                .count(|r: &GetSonglistDetailResponse| Some(r.songs.len() as i64)),
        )
    }

    /// Hot playlist categories (`music.web_category_svr :: get_hot_category`).
    pub fn get_categories(&self) -> CgiRequest<GetSonglistCategoriesResponse> {
        self.cgi("music.web_category_svr", "get_hot_category", json!({"qq": ""}))
    }

    /// Playlists in a category (1-based `page`, `size` items per page).
    pub fn get_by_category(&self, category_id: i64, page: i64, size: i64) -> Paged<GetCategorySonglistsResponse> {
        let zero_page = (page - 1).max(0);
        Paged::new(
            self.cgi(
                "music.playlist.PlayListCategory",
                "get_category_content",
                json!({
                    "caller": "0",
                    "category_id": category_id,
                    "page": zero_page,
                    "size": size,
                    "use_page": 1,
                }),
            ),
            PageStrategy::new("page")
                .start_page(0)
                .page_size(size)
                .has_more(|r: &GetCategorySonglistsResponse| r.songlists.is_empty().then_some(false))
                .total(|r: &GetCategorySonglistsResponse| Some(r.total))
                .count(|r: &GetCategorySonglistsResponse| Some(r.songlists.len() as i64)),
        )
    }

    /// Fetch an AI or owned playlist by `dirid` (`music.srfDissInfo.aiDissInfo :: uniform_get_Dissinfo`).
    ///
    /// Use [`DAILY_RECOMMEND_DIRID`] (`202`) for daily recommended songs, or an owned
    /// playlist's `dirid` to retrieve editable metadata (`title`, `desc`, `picurl`, `dir_show`, `tags`).
    pub fn get_ai_diss_info(
        &self,
        dirid: i64,
        credential: Option<Credential>,
    ) -> CgiRequest<GetSonglistDetailResponse> {
        self.cgi(
            "music.srfDissInfo.aiDissInfo",
            "uniform_get_Dissinfo",
            json!({
                "dirid": dirid,
                "optype": 3,
                "tag": 1,
                "userinfo": 0,
                "pic_dpi": 300,
            }),
        )
        .require_login(true)
        .credential_opt(credential)
    }

    /// Create a playlist (login required).
    pub fn create(&self, dirname: &str, credential: Option<Credential>) -> CgiRequest<CreateDeleteSonglistResp> {
        self.create_with(dirname, false, credential)
    }

    /// Create a public or private playlist (login required).
    ///
    /// When `is_private` is `true`, sets `dirShow = 2` so the playlist is private.
    pub fn create_with(
        &self,
        dirname: &str,
        is_private: bool,
        credential: Option<Credential>,
    ) -> CgiRequest<CreateDeleteSonglistResp> {
        let mut param = json!({"dirName": dirname});
        if is_private {
            param["dirShow"] = json!(2);
        }
        self.cgi("music.musicasset.PlaylistBaseWrite", "AddPlaylist", param)
            .require_login(true)
            .credential_opt(credential)
    }

    /// Delete a playlist (login required).
    pub fn delete(&self, dirid: i64, credential: Option<Credential>) -> CgiRequest<CreateDeleteSonglistResp> {
        self.cgi("music.musicasset.PlaylistBaseWrite", "DelPlaylist", json!({"dirId": dirid}))
            .require_login(true)
            .credential_opt(credential)
    }

    /// Edit an owned playlist's metadata (`music.musicasset.PlaylistBaseWrite :: EditPlaylist`).
    pub fn edit(
        &self,
        params: EditSonglistParams,
        credential: Option<Credential>,
    ) -> CgiRequest<CreateDeleteSonglistResp> {
        let tags = params.tags.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        self.cgi(
            "music.musicasset.PlaylistBaseWrite",
            "EditPlaylist",
            json!({
                "dirId": params.dirid,
                "mask": params.mask,
                "dirNewName": params.name,
                "dirNewDesc": params.desc,
                "dirNewPicUrl": params.pic_url,
                "dirNewPicUrl2": params.pic_url2,
                "dirNewtaglist": tags,
                "dirShow": params.dir_show,
            }),
        )
        .require_login(true)
        .credential_opt(credential)
    }

    /// Rename an owned playlist while preserving its existing description, cover, tags, and visibility.
    pub async fn rename(
        &self,
        dirid: i64,
        new_name: &str,
        credential: Option<Credential>,
    ) -> Result<CreateDeleteSonglistResp> {
        let detail = self.get_ai_diss_info(dirid, credential.clone()).send().await?;
        let mut params = EditSonglistParams::from_info(&detail.info).with_name(new_name);
        if params.dirid == 0 {
            params.dirid = dirid;
        }
        self.edit(params, credential).send().await
    }

    /// Check whether playlists are subscribed by the logged-in user (`music.musicasset.PlaylistFavRead :: IsPlaylistFan`).
    pub fn is_fav(&self, tids: &[i64], credential: Option<Credential>) -> CgiRequest<FavStatusResponse> {
        self.cgi("music.musicasset.PlaylistFavRead", "IsPlaylistFan", json!({"v_tid": tids}))
            .require_login(true)
            .credential_opt(credential)
    }

    /// Add `(song_id, song_type)` pairs, `song_type` being the `Song.type` of
    /// read APIs. `Ok(false)` when nothing changed.
    pub async fn add_songs(
        &self,
        dirid: i64,
        songs: &[(i64, i64)],
        tid: i64,
        credential: Option<Credential>,
    ) -> Result<bool> {
        Ok(self.add_songs_outcome(dirid, songs, tid, credential).await? == SonglistWrite::Changed)
    }

    /// Like [`Self::add_songs`], telling "already there" apart from a rejected write.
    pub async fn add_songs_outcome(
        &self,
        dirid: i64,
        songs: &[(i64, i64)],
        tid: i64,
        credential: Option<Credential>,
    ) -> Result<SonglistWrite> {
        let request = self
            .cgi::<Value>("music.musicasset.PlaylistDetailWrite", "AddSonglist", oper_param(dirid, songs, tid))
            .require_login(true)
            .preserve_bool(true);
        write_outcome(request.credential_opt(credential).send().await)
    }

    /// Remove `(song_id, song_type)` pairs, `song_type` being the `Song.type` of
    /// read APIs. `Ok(false)` when nothing changed.
    pub async fn del_songs(
        &self,
        dirid: i64,
        songs: &[(i64, i64)],
        tid: i64,
        credential: Option<Credential>,
    ) -> Result<bool> {
        Ok(self.del_songs_outcome(dirid, songs, tid, credential).await? == SonglistWrite::Changed)
    }

    /// Like [`Self::del_songs`], telling "not there" apart from a rejected write.
    pub async fn del_songs_outcome(
        &self,
        dirid: i64,
        songs: &[(i64, i64)],
        tid: i64,
        credential: Option<Credential>,
    ) -> Result<SonglistWrite> {
        let request = self
            .cgi::<Value>("music.musicasset.PlaylistDetailWrite", "DelSonglist", oper_param(dirid, songs, tid))
            .require_login(true);
        write_outcome(request.credential_opt(credential).send().await)
    }

    /// Reorder the playlist to the given `(song_id, song_type)` order.
    ///
    /// `songs` must list **every** song of the playlist: a partial list still
    /// succeeds but scrambles the order of the omitted songs. A song that is
    /// not in the playlist fails with code 80095.
    pub async fn reorder_songs(
        &self,
        dirid: i64,
        songs: &[(i64, i64)],
        tid: i64,
        credential: Option<Credential>,
    ) -> Result<bool> {
        let data = self
            .cgi::<Value>(
                "music.musicasset.PlaylistDetailWrite",
                "SeqSonglist",
                json!({"dirId": dirid, "tid": tid, "v_songPair": song_pairs(songs)}),
            )
            .require_login(true)
            .credential_opt(credential)
            .send()
            .await?;
        Ok(data.get("retCode").and_then(Value::as_i64) == Some(0))
    }

    /// Add songs to "I like".
    pub async fn like_song(&self, songs: &[(i64, i64)], credential: Option<Credential>) -> Result<bool> {
        self.add_songs(LIKE_DIRID, songs, 0, credential).await
    }

    /// Remove songs from "I like".
    pub async fn unlike_song(&self, songs: &[(i64, i64)], credential: Option<Credential>) -> Result<bool> {
        self.del_songs(LIKE_DIRID, songs, 0, credential).await
    }
}

fn write_outcome(result: Result<Value>) -> Result<SonglistWrite> {
    match result {
        Ok(data) => Ok(match data.get("retCode").and_then(Value::as_i64) {
            Some(0) => SonglistWrite::Changed,
            code => SonglistWrite::Rejected(code.unwrap_or(-1)),
        }),
        Err(err) if err.code() == Some(NOOP_CODE) => Ok(SonglistWrite::Unchanged),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;
    use crate::testing::*;

    #[tokio::test]
    async fn detail_paging() {
        let (client, mock) = mock_client();
        push_cgi(
            &mock,
            json!({"hasmore": 1, "total_song_num": 3, "songlist": [{"id": 1, "mid": "a"}, {"id": 2, "mid": "b"}]}),
        );
        push_cgi(&mock, json!({"hasmore": 0, "total_song_num": 3, "songlist": [{"id": 3, "mid": "c"}]}));
        let songs = client
            .songlist()
            .get_detail_with(7, SonglistDetailOptions { num: 2, ..SonglistDetailOptions::default() })
            .collect_items(None)
            .await
            .unwrap();
        assert_eq!(songs.len(), 3);
        let req = last_req0(&mock);
        assert_eq!(req["param"]["disstid"], 7);
        assert_eq!(req["param"]["song_begin"], 2);
        assert_eq!(req["param"]["tag"], 1);
        assert_eq!(req["param"]["onlysonglist"], 0);

        push_cgi(&mock, json!({"songlist": [{"track_info": {"id": 10, "mid": "w1"}}]}));
        let fallback = client.songlist().get_playlist_detail(7, 0, 0, 50, None).await.unwrap();
        assert_eq!(fallback.songs[0].mid, "w1");
        let body = last_body(&mock);
        assert_eq!(body["comm"]["platform"], "yqq.json");
        assert_eq!(body["req_0"]["module"], "music.playlist.PlayListDataServer");
        assert_eq!(body["req_0"]["method"], "GetPlaylistDetail");
        assert_eq!(body["req_0"]["param"], json!({"id": 7, "uin": 0, "song_begin": 0, "song_num": 50}));
    }

    #[tokio::test]
    async fn failed_page_can_be_retried() {
        let (client, mock) = mock_client();
        push_cgi(&mock, json!({"hasmore": 1, "total_song_num": 2, "songlist": [{"id": 1, "mid": "a"}]}));
        let options = SonglistDetailOptions { num: 1, ..SonglistDetailOptions::default() };
        let mut pager = client.songlist().get_detail_with(7, options).pager(None);
        assert_eq!(pager.next_page().await.unwrap().unwrap().songs.len(), 1);
        mock.push_response(crate::transport::Response::new(500, "boom"));
        assert!(pager.next_page().await.unwrap().is_err());
        assert!(pager.has_more());
        push_cgi(&mock, json!({"hasmore": 0, "total_song_num": 2, "songlist": [{"id": 2, "mid": "b"}]}));
        let page = pager.next_page().await.unwrap().unwrap();
        assert_eq!(page.songs[0].id, 2);
        assert_eq!(last_req0(&mock)["param"]["song_begin"], 1);
        assert!(pager.next_page().await.is_none());
    }

    #[tokio::test]
    async fn create_delete_and_songs() {
        let (client, mock) = logged_in_client();
        push_cgi(&mock, json!({"retCode": 0, "result": {"tid": 9, "dirId": 3, "dirName": "x"}}));
        let created = client.songlist().create("x", None).await.unwrap();
        assert_eq!(created.id, 9);
        assert_eq!(last_req0(&mock)["param"], json!({"dirName": "x"}));
        push_cgi(&mock, json!({"retCode": 0, "result": {"tid": 10, "dirId": 4, "dirName": "secret"}}));
        let private_created = client.songlist().create_with("secret", true, None).await.unwrap();
        assert_eq!(private_created.id, 10);
        assert_eq!(last_req0(&mock)["param"], json!({"dirName": "secret", "dirShow": 2}));
        push_cgi(&mock, json!({"retCode": 0}));
        client.songlist().delete(3, None).await.unwrap();
        assert_eq!(last_req0(&mock)["param"], json!({"dirId": 3}));

        push_cgi(&mock, json!({"retCode": 0}));
        assert!(client.songlist().like_song(&[(1, 0), (2, 1)], None).await.unwrap());
        let req = last_req0(&mock);
        assert_eq!(req["method"], "AddSonglist");
        assert_eq!(req["param"]["dirId"], 201);
        assert_eq!(req["param"]["bFmtUtf8"], true);
        assert_eq!(req["param"]["v_songInfo"], json!([{"songId": 1, "songType": 0}, {"songId": 2, "songType": 0}]));

        push_cgi_code(&mock, NOOP_CODE, json!({}));
        assert!(!client.songlist().unlike_song(&[(1, 0)], None).await.unwrap());
        assert_eq!(last_req0(&mock)["param"]["bFmtUtf8"], 1);

        push_cgi(&mock, json!({"retCode": 3}));
        assert!(!client.songlist().add_songs(5, &[(1, 0)], 0, None).await.unwrap());

        // The outcome variants tell the three `Ok` cases apart.
        let songlist = client.songlist();
        push_cgi(&mock, json!({"retCode": 0}));
        assert_eq!(songlist.add_songs_outcome(5, &[(1, 0)], 0, None).await.unwrap(), SonglistWrite::Changed);
        push_cgi_code(&mock, NOOP_CODE, json!({}));
        let unchanged = songlist.del_songs_outcome(5, &[(1, 0)], 0, None).await.unwrap();
        assert_eq!(unchanged, SonglistWrite::Unchanged);
        assert!(unchanged.is_confirmed());
        push_cgi(&mock, json!({"retCode": 3}));
        let rejected = songlist.add_songs_outcome(5, &[(1, 0)], 0, None).await.unwrap();
        assert_eq!(rejected, SonglistWrite::Rejected(3));
        assert!(!rejected.is_confirmed());
        push_cgi_code(&mock, 2000, json!({}));
        assert!(client.songlist().del_songs(5, &[(1, 0)], 0, None).await.is_err());
    }

    #[test]
    fn write_type_mapping() {
        let cases = [
            (0, 0),
            (1, 0),
            (2, 1),
            (3, 1),
            (4, 1),
            (5, 5),
            (6, 1),
            (110, 1),
            (111, 111),
            (112, 112),
            (113, 113),
            (114, 1),
        ];
        for (read, write) in cases {
            let param = oper_param(2, &[(100, read)], 123);
            assert_eq!(param["v_songInfo"], json!([{"songId": 100, "songType": write}]), "type {read}");
        }
    }

    #[tokio::test]
    async fn reorder_songs() {
        let (client, mock) = logged_in_client();
        push_cgi(&mock, json!({"retCode": 0}));
        assert!(client.songlist().reorder_songs(3, &[(2, 1), (1, 111)], 9, None).await.unwrap());
        let req = last_req0(&mock);
        assert_eq!(req["module"], "music.musicasset.PlaylistDetailWrite");
        assert_eq!(req["method"], "SeqSonglist");
        assert_eq!(
            req["param"],
            json!({"dirId": 3, "tid": 9, "v_songPair": [{"songId": 2, "songType": 0}, {"songId": 1, "songType": 111}]})
        );

        push_cgi(&mock, json!({"retCode": 1}));
        assert!(!client.songlist().reorder_songs(3, &[(1, 0)], 0, None).await.unwrap());
        push_cgi_code(&mock, 80095, json!({}));
        assert!(client.songlist().reorder_songs(3, &[(7, 0)], 0, None).await.is_err());
    }

    #[tokio::test]
    async fn requires_login() {
        let (client, mock) = mock_client();
        let err = client.songlist().like_song(&[(1, 0)], None).await.unwrap_err();
        assert!(matches!(err, Error::CredentialInvalid(_)));
        let err = client.songlist().reorder_songs(1, &[(1, 0)], 0, None).await.unwrap_err();
        assert!(matches!(err, Error::CredentialInvalid(_)));
        assert_eq!(mock.request_count(), 0);
        push_cgi(&mock, json!({"retCode": 0}));
        assert!(client.songlist().like_song(&[(1, 0)], Some(Credential::new(1, "k"))).await.unwrap());
    }

    #[tokio::test]
    async fn categories_and_category_paging() {
        let (client, mock) = mock_client();
        push_cgi(
            &mock,
            json!({"category": [{"group_id": 1, "group_name": "语种", "items": [{"item_id": 165, "item_name": "国语"}]}]}),
        );
        let cats = client.songlist().get_categories().await.unwrap();
        assert_eq!(cats.items().len(), 1);
        assert_eq!(last_req0(&mock)["module"], "music.web_category_svr");
        assert_eq!(last_req0(&mock)["method"], "get_hot_category");
        assert_eq!(last_req0(&mock)["param"], json!({"qq": ""}));

        push_cgi(
            &mock,
            json!({"retcode": 0, "content": {"total_cnt": 3, "v_item": [{"basic": {"tid": 1}}, {"basic": {"tid": 2}}]}}),
        );
        push_cgi(&mock, json!({"retcode": 0, "content": {"total_cnt": 3, "v_item": [{"basic": {"tid": 3}}]}}));
        let lists = client.songlist().get_by_category(165, 1, 2).collect_items(None).await.unwrap();
        assert_eq!(lists.len(), 3);
        assert_eq!(last_req0(&mock)["module"], "music.playlist.PlayListCategory");
        assert_eq!(last_req0(&mock)["method"], "get_category_content");
        assert_eq!(
            last_req0(&mock)["param"],
            json!({"caller": "0", "category_id": 165, "page": 1, "size": 2, "use_page": 1})
        );
    }

    #[tokio::test]
    async fn ai_diss_info_edit_and_rename() {
        let (client, mock) = logged_in_client();
        push_cgi(
            &mock,
            json!({
                "dirinfo": {
                    "dirid": 7,
                    "title": "旧名",
                    "desc": "简介",
                    "picurl": "https://img/cover.jpg",
                    "picurl2": "",
                    "dir_show": 2,
                    "tag": [{"id": 11, "name": "流行"}, {"id": 22, "name": "华语"}]
                },
                "songlist": [{"id": 1, "mid": "m"}]
            }),
        );
        push_cgi(&mock, json!({"retCode": 0, "result": {"tid": 99, "dirId": 7, "dirName": "新名"}}));
        let renamed = client.songlist().rename(7, "新名", None).await.unwrap();
        assert_eq!((renamed.id, renamed.dirid, renamed.name.as_str()), (99, 7, "新名"));
        let req = last_req0(&mock);
        assert_eq!(req["module"], "music.musicasset.PlaylistBaseWrite");
        assert_eq!(req["method"], "EditPlaylist");
        assert_eq!(
            req["param"],
            json!({
                "dirId": 7,
                "mask": 95,
                "dirNewName": "新名",
                "dirNewDesc": "简介",
                "dirNewPicUrl": "https://img/cover.jpg",
                "dirNewPicUrl2": "",
                "dirNewtaglist": "11,22",
                "dirShow": 2,
            })
        );

        push_cgi(&mock, json!({"m_fan": {"99": true, "100": false}}));
        let fan = client.songlist().is_fav(&[99, 100], None).await.unwrap();
        assert!(fan.is_fav_id(99) && !fan.is_fav_id(100));
        assert_eq!(last_req0(&mock)["module"], "music.musicasset.PlaylistFavRead");
        assert_eq!(last_req0(&mock)["method"], "IsPlaylistFan");
        assert_eq!(last_req0(&mock)["param"], json!({"v_tid": [99, 100]}));
    }
}
