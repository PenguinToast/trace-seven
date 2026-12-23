//! Run the listener's request and cookie policy against in-memory requests.
//! The caller forwards accepted metadata to the real account handler.
use super::*;
use crate::app::AccountResponse;

pub(crate) struct Browser {
    policy: Policy,
    client: Client,
}

impl Browser {
    pub(crate) fn new(origin: &str, registration: bool, google: bool) -> Self {
        Self {
            policy: Policy::configured(origin.starts_with("https://"), registration, false, google),
            client: Client {
                origin: origin.into(),
                address: "127.0.0.1".into(),
                network: "127.0.0.1".into(),
            },
        }
    }

    pub(crate) async fn admit(
        &self,
        path: &str,
        cookie: &str,
        size: usize,
    ) -> Result<app::Request, AccountResponse> {
        let req = Request::builder()
            .method(if path.starts_with("/api/account") || path == "/ws" {
                Method::GET
            } else {
                Method::POST
            })
            .uri(path)
            .header(ORIGIN, &self.client.origin)
            .header(CONTENT_TYPE, "application/json")
            .header(COOKIE, cookie)
            .body(())
            .unwrap();
        if path == "/ws" {
            return Ok(metadata(
                &req,
                &self.client,
                self.policy.socket(req.headers(), &self.client.origin),
            ));
        }
        let upload = AccountUpload::for_path(req.uri().path());
        let result = if size > upload.limit {
            Dispatch::Reply(upload.oversized())
        } else {
            self.policy.dispatch(&req, &self.client.origin)
        };
        match result {
            Dispatch::Forward(access) => Ok(metadata(&req, &self.client, access)),
            Dispatch::Reply(response) => {
                let (head, body) = response.into_parts();
                let data = body.collect().await.unwrap().to_bytes();
                Err(AccountResponse {
                    status: head.status.as_u16(),
                    headers: head
                        .headers
                        .iter()
                        .map(|(k, v)| (k.to_string(), v.to_str().unwrap().into()))
                        .collect(),
                    body: serde_json::from_slice(&data).unwrap(),
                })
            }
        }
    }
}
