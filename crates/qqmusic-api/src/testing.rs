//! Test helpers (only compiled for tests).

use serde_json::{Map, Value, json};

use crate::algorithms::{ag1_decrypt_request, ag1_xor_response};
use crate::client::{Client, QimeiMode};
use crate::credential::Credential;
use crate::device::{Device, DeviceProfile, Qimei};
use crate::transport::mock::MockTransport;
use crate::transport::{Request, Response};

/// Client backed by a mock transport (no QIMEI/session/rate limit).
pub(crate) fn mock_client() -> (Client, MockTransport) {
    let mock = MockTransport::new();
    let client = Client::builder()
        .transport(mock.clone())
        .device(Device::generate(Some(DeviceProfile::Vivo), Some(1)))
        .qimei(QimeiMode::Fixed(Qimei { q16: "q16".into(), q36: "q36".into() }))
        .android_session(false)
        .rate_limit(None)
        .build()
        .expect("client");
    (client, mock)
}

/// Mock client with a logged-in credential.
pub(crate) fn logged_in_client() -> (Client, MockTransport) {
    let (client, mock) = mock_client();
    client.set_credential(Credential::new(10_001, "Q_H_L_key"));
    (client, mock)
}

/// CGI envelope answering every `req_N` with `data`.
pub(crate) fn reply_all(
    data: Value,
) -> impl Fn(&Request) -> Result<Response, crate::transport::TransportError> + Send + Sync + 'static {
    move |req: &Request| {
        let body = req.json_body().unwrap_or_default();
        let mut out = Map::new();
        out.insert("code".into(), json!(0));
        if let Some(obj) = body.as_object() {
            for key in obj.keys().filter(|k| k.starts_with("req_")) {
                out.insert(key.clone(), json!({"code": 0, "data": data.clone()}));
            }
        }
        Ok(Response::json(&Value::Object(out)))
    }
}

/// Queue a single successful CGI response.
pub(crate) fn push_cgi(mock: &MockTransport, data: Value) {
    mock.push_response(Response::json(&json!({"code": 0, "req_0": {"code": 0, "data": data}})));
}

/// Queue a single successful Web `ag-1` XOR-masked CGI response.
#[allow(dead_code)]
pub(crate) fn push_ag1_cgi(mock: &MockTransport, data: Value) {
    let bytes = serde_json::to_vec(&json!({"code": 0, "req_0": {"code": 0, "data": data}})).unwrap_or_default();
    mock.push_response(Response::new(200, ag1_xor_response(&bytes)));
}

/// Queue a single CGI sub-response with an error code.
pub(crate) fn push_cgi_code(mock: &MockTransport, code: i64, data: Value) {
    mock.push_response(Response::json(&json!({"code": 0, "req_0": {"code": code, "data": data}})));
}

/// `req_0` of the last request.
pub(crate) fn last_req0(mock: &MockTransport) -> Value {
    last_body(mock)["req_0"].clone()
}

/// JSON body of the last request.
pub(crate) fn last_body(mock: &MockTransport) -> Value {
    let req = mock.last_request().expect("last request");
    if let Some(json) = req.json_body() {
        return json;
    }
    if let crate::transport::Body::Raw { data, .. } = &req.body
        && let Some(plain) = ag1_decrypt_request(data)
        && let Ok(json) = serde_json::from_slice(&plain)
    {
        return json;
    }
    panic!("last request has neither JSON nor ag-1 encrypted JSON body");
}

/// Transport that yields for a while before delegating, so concurrent callers
/// overlap with an in-flight request (used by single-flight tests).
#[derive(Clone)]
pub(crate) struct SlowTransport(pub MockTransport);

#[async_trait::async_trait]
impl crate::transport::Transport for SlowTransport {
    async fn send(&self, request: Request) -> Result<Response, crate::error::TransportError> {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        self.0.send(request).await
    }
}
