use arche::aws::ses::SESClient;
use arche::aws_sdk_sesv2::{
    Client,
    config::{BehaviorVersion, Config, Credentials, Region},
};
use serde_json::{Value, json};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers};

async fn mock_ses() -> (MockServer, SESClient) {
    let server = MockServer::start().await;
    Mock::given(matchers::method("POST"))
        .and(matchers::path("/v2/email/outbound-emails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "MessageId": "msg-1" })))
        .mount(&server)
        .await;

    let config = Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new("ap-south-1"))
        .credentials_provider(Credentials::new("test", "test", None, None, "test"))
        .endpoint_url(server.uri())
        .build();
    let ses = SESClient::new(Client::from_conf(config));
    (server, ses)
}

async fn sent_body(server: &MockServer) -> Value {
    let requests = server.received_requests().await.expect("requests recorded");
    assert_eq!(requests.len(), 1);
    requests[0].body_json().expect("request body is JSON")
}

#[tokio::test]
async fn send_email_marks_all_content_as_utf8() {
    let (server, ses) = mock_ses().await;

    let id = ses
        .send_email("a@e.co", "b@e.co", "नमस्ते", "₹100", Some("<p>🎉</p>"))
        .await
        .expect("email sends");
    assert_eq!(id, "msg-1");

    let body = sent_body(&server).await;
    assert_eq!(
        body["Content"]["Simple"],
        json!({
            "Subject": { "Data": "नमस्ते", "Charset": "UTF-8" },
            "Body": {
                "Text": { "Data": "₹100", "Charset": "UTF-8" },
                "Html": { "Data": "<p>🎉</p>", "Charset": "UTF-8" },
            },
        })
    );
    assert!(body.get("ReplyToAddresses").is_none());
    assert!(body.get("ConfigurationSetName").is_none());
}

#[tokio::test]
async fn send_email_applies_client_options() {
    let (server, ses) = mock_ses().await;

    ses.with_reply_to("help@e.co")
        .with_reply_to("ops@e.co")
        .with_configuration_set("transactional")
        .send_email("a@e.co", "b@e.co", "Hi", "Hi", None)
        .await
        .expect("email sends");

    let body = sent_body(&server).await;
    assert_eq!(body["ReplyToAddresses"], json!(["help@e.co", "ops@e.co"]));
    assert_eq!(body["ConfigurationSetName"], "transactional");
}

#[tokio::test]
async fn send_templated_email_applies_client_options() {
    let (server, ses) = mock_ses().await;

    ses.with_reply_to("help@e.co")
        .with_configuration_set("transactional")
        .send_templated_email("a@e.co", "b@e.co", "Welcome", "{}")
        .await
        .expect("email sends");

    let body = sent_body(&server).await;
    assert_eq!(body["ReplyToAddresses"], json!(["help@e.co"]));
    assert_eq!(body["ConfigurationSetName"], "transactional");
    assert_eq!(body["Content"]["Template"]["TemplateName"], "Welcome");
}
