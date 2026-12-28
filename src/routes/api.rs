use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::node_api;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.post("/node/enroll", node_api::enroll);
    route.post("/node/heartbeat", node_api::heartbeat);
    route.post("/node/jobs/claim", node_api::claim_job);
    route.post("/node/jobs/complete", node_api::complete_job);
}
