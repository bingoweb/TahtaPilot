use super::world::{Answer, Server};
use reqwest::Method;
use serde_json::json;

fn report() -> serde_json::Value {
    json!({"platform":"windows","version":"dev","stage":"settings","code":"invalid-settings",
        "settingsFile":true,"identityFile":false,"receiptFile":false,"packagedDefaults":false})
}

#[tokio::test]
async fn report_is_untrusted_and_does_not_enroll_a_board() {
    let server = Server::start().await;
    assert_eq!(server.post("/v1/board-report", &report()).await.status, 204);
    assert_eq!(server.get("/v1/lab/board-reports").await.status, 401);
    let reports = server.lab(Method::GET, "board-reports", "").await.json();
    assert_eq!(reports[0]["trusted"], false);
    assert_eq!(reports[0]["report"], report());
    assert!(reports[0]["receivedAt"].as_i64().unwrap() > 0);
    assert_eq!(
        server.lab(Method::GET, "boards", "").await.json(),
        json!([])
    );
    assert_eq!(server.get("/v1/board-report").await.status, 404);
}

#[tokio::test]
async fn report_rejects_private_fields_bad_codes_and_large_bodies() {
    let server = Server::start().await;
    for (field, value) in [
        ("message", json!("secret path")),
        ("version", json!("username")),
        ("code", json!("arbitrary")),
        ("identityFile", json!("private")),
    ] {
        let mut value_report = report();
        value_report[field] = value;
        assert_eq!(
            server.post("/v1/board-report", &value_report).await.status,
            400
        );
    }
    let answer = Answer::of(
        server
            .ask(Method::POST, "/v1/board-report")
            .body("x".repeat(1025)),
    )
    .await;
    assert_eq!(answer.status, 413);
    assert_eq!(
        server.lab(Method::GET, "board-reports", "").await.json(),
        json!([])
    );
}

#[tokio::test]
async fn report_has_an_independent_rate_limit() {
    let server = Server::start().await;
    for n in 0..11 {
        let answer = server.post_again("/v1/board-report", &report()).await;
        assert_eq!(answer.status, if n < 10 { 204 } else { 429 });
    }
    let answer = server.post_again("/v1/board/enroll", &json!({})).await;
    assert_ne!(answer.status, 429);
}

#[tokio::test]
async fn report_read_is_hidden_when_lab_is_disabled() {
    let server = Server::with(&[("TP_LAB_TOKEN", "")]).await;
    assert_eq!(server.get("/v1/lab/board-reports").await.status, 404);
}
