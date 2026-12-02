use laravel::Application;
use laravel::config::Env;
use laravel::http::client;
use laravel_rust_semrush::{Semrush, SemrushConfig, SemrushError, Target, parse_csv};

fn semrush() -> Semrush {
    Semrush::new(SemrushConfig {
        key: "k".into(),
        ..SemrushConfig::default()
    })
}

#[test]
fn parses_escaped_csv() {
    let rows =
        parse_csv("\"Keyword\";\"Search Volume\"\r\n\"say \"\"hi\"\";x\";\"880\"\n\n\"solo\"\n");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["Keyword"], "say \"hi\";x");
    assert_eq!(rows[0]["Search Volume"], "880");
    assert_eq!(rows[1]["Search Volume"], "", "missing cells are empty");
    assert!(parse_csv("Keyword\n").is_empty());
}

#[tokio::test]
async fn runs_reports() {
    Application::configure()
        .replace_env(Env::default())
        .create()
        .scope(async || {
            let http = client::fake().with(
                "*",
                client::response().body("\"Keyword\";\"Keyword Difficulty Index\"\n\"rust\";\"72\""),
            );
            let semrush = semrush();
            let rows = semrush.keyword_difficulty("rust", None).await.unwrap();
            assert_eq!(rows[0]["Keyword Difficulty Index"], "72");
            semrush
                .backlinks("example.com", Target::Url, Some(5))
                .await
                .unwrap();

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.semrush.com/?phrase=rust&database=us&type=phrase_kdi&export_columns=Ph%2CKd&key=k&export_escape=1"
            );
            assert!(sent[1].url().contains("target_type=url"));
            assert!(sent[1].url().contains("display_limit=5"));
        })
        .await;
}

#[tokio::test]
async fn error_bodies_fail() {
    Application::configure()
        .replace_env(Env::default())
        .create()
        .scope(async || {
            let _http =
                client::fake().with("*", client::response().body("ERROR 50 :: NOTHING FOUND"));
            let Err(SemrushError::Api { status, message }) =
                semrush().domain_overview("nope.test").await
            else {
                panic!("expected an API error");
            };
            assert_eq!(
                (status, message.as_str()),
                (200, "ERROR 50 :: NOTHING FOUND")
            );
        })
        .await;
}
