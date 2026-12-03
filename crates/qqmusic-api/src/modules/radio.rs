//! Radio APIs (`pf.radiosvr`).

use serde_json::json;

use crate::credential::Credential;
use crate::models::radio::{GetRadioListResponse, GetRadioSongsResponse};
use crate::request::CgiRequest;

api_module! {
    /// Radio APIs.
    RadioApi
}

impl RadioApi {
    /// Radio channel groups (`pf.radiosvr :: GetRadiolist`, login required).
    pub fn get_list(&self, credential: Option<Credential>) -> CgiRequest<GetRadioListResponse> {
        let uin = credential.as_ref().map_or_else(|| self.client.credential().uin(), Credential::uin);
        self.cgi("pf.radiosvr", "GetRadiolist", json!({"uin": uin})).require_login(true).credential_opt(credential)
    }

    /// Fetch songs from a radio channel (`pf.radiosvr :: GetRadiosonglist`, login required).
    ///
    /// For radio `99` ("Guess you like"), prefer [`crate::modules::recommend::RecommendApi::get_guess_recommend_with`].
    pub fn get_songs(
        &self,
        radio_id: i64,
        firstplay: bool,
        num: i64,
        credential: Option<Credential>,
    ) -> CgiRequest<GetRadioSongsResponse> {
        self.cgi("pf.radiosvr", "GetRadiosonglist", json!({"id": radio_id, "firstplay": firstplay, "num": num}))
            .require_login(true)
            .credential_opt(credential)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;
    use crate::testing::*;

    #[tokio::test]
    async fn radio_list_and_songs() {
        let (anon, _) = mock_client();
        assert!(matches!(anon.radio().get_list(None).await, Err(Error::CredentialInvalid(_))));
        assert!(matches!(anon.radio().get_songs(101, false, 9, None).await, Err(Error::CredentialInvalid(_))));

        let (client, mock) = logged_in_client();
        push_cgi(
            &mock,
            json!({"radio_list": [{"id": 1, "name": "场景", "list": [{"id": 101, "title": "工作", "pic_url": "p"}]}]}),
        );
        let list = client.radio().get_list(None).await.unwrap();
        assert_eq!(list.items().len(), 1);
        let req = last_req0(&mock);
        assert_eq!(req["module"], "pf.radiosvr");
        assert_eq!(req["method"], "GetRadiolist");
        assert_eq!(req["param"], json!({"uin": "10001"}));

        push_cgi(&mock, json!({"track_list": [{"id": 7, "mid": "m7"}]}));
        let songs = client.radio().get_songs(101, false, 9, None).await.unwrap();
        assert_eq!(songs.songs[0].mid, "m7");
        let req = last_req0(&mock);
        assert_eq!(req["module"], "pf.radiosvr");
        assert_eq!(req["method"], "GetRadiosonglist");
        assert_eq!(req["param"], json!({"id": 101, "firstplay": 0, "num": 9}));
    }
}
