use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{api_v1, node_api};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/v1/me", api_v1::me);
    route.get("/v1/websites", api_v1::websites);
    route.get("/v1/billing", api_v1::billing);

    route.post("/node/enroll", node_api::enroll);
    route.post("/node/heartbeat", node_api::heartbeat);
    route.post("/node/jobs/claim", node_api::claim_job);
    route.post("/node/jobs/complete", node_api::complete_job);
}
