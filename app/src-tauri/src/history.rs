//! Bucketed history from the service's 24/7 sampler (plan Q64), relayed to the Analytics tab.

use supercharge_cli::{call, Server};
use supercharge_core::protocol::{Bucket, ErrorCode, HistoryRange, Request, Response};

pub fn fetch(range: HistoryRange) -> Result<Vec<Bucket>, String> {
    from_reply(call(Server::Service, &Request::History { range }))
}

/// Plain strings the UI shows as-is: any pipe failure means the service is not there to ask.
fn from_reply(reply: Result<Response, String>) -> Result<Vec<Bucket>, String> {
    match reply {
        Ok(Response::History { buckets }) => Ok(buckets),
        Err(_) => Err("History needs the Supercharger service".into()),
        // An older service does not know the verb and refuses it as a bad request.
        Ok(Response::Error { code: ErrorCode::BadRequest, .. }) => Err("History needs the updated service".into()),
        Ok(other) => Err(format!("unexpected history reply: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_core::protocol::{Bucket, ErrorCode, Response};

    #[test]
    fn history_maps_replies_and_errors() {
        let b = Bucket { t: 1, cpu_pct: Some(5.0), ..Bucket::default() };
        assert_eq!(from_reply(Ok(Response::History { buckets: vec![b.clone()] })), Ok(vec![b]));
        assert_eq!(from_reply(Err("the Supercharger service is not running".into())), Err("History needs the Supercharger service".into()));
        assert_eq!(from_reply(Ok(Response::err(ErrorCode::BadRequest))), Err("History needs the updated service".into()));
        assert!(from_reply(Ok(Response::Pong)).is_err());
    }
}
