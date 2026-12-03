![Laravel Rust Semrush](banners/laravel-rust-semrush.png)

# Laravel Rust Semrush

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-semrush?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-semrush/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-semrush/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-semrush/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-semrush?style=flat-square)](LICENSE.md)

Semrush Analytics API client for [Laravel for Rust](https://laravel.com/rust). It covers:

- domain reports: overview, organic keywords, competitors;
- keyword reports: overview, related keywords, difficulty;
- backlinks: overview and list.

Semrush answers in `;`-separated CSV. Each report comes back as `Vec<Row>`, one `BTreeMap<String, String>` per line, keyed by Semrush's column labels.

Built on the framework's HTTP client — `laravel::http::client::fake()` works in your tests.

Rust port of [jeffersongoncalves/laravel-semrush](https://github.com/jeffersongoncalves/laravel-semrush).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-semrush = { git = "https://github.com/jeffersongoncalves/laravel-rust-semrush" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_semrush::SemrushServiceProvider);
    })
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `SEMRUSH_API_KEY` | — | API key |
| `SEMRUSH_DATABASE` | `us` | Default regional database |
| `SEMRUSH_BASE_URL` | `https://api.semrush.com` | API base URL |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_semrush::{Semrush, SemrushError, Target};

async fn example(semrush: Inject<Semrush>) -> Result<(), SemrushError> {
    let ranks = semrush.domain_overview("example.com").await?;
    let keywords = semrush.domain_organic("example.com", Some("br"), Some(50)).await?;
    for row in &keywords {
        println!("{} → position {}", row["Keyword"], row["Position"]);
    }

    semrush.keyword_difficulty("laravel", None).await?;
    semrush.related_keywords("laravel", None, Some(20)).await?;
    semrush.backlinks("example.com", Target::RootDomain, Some(100)).await?;

    // Any other report: type, export_columns and its params (key is added).
    semrush.get(&[("type", "phrase_organic".into()), ("phrase", "rust".into()), ("database", "us".into())]).await?;
    Ok(())
}
```

Errors:

- `Api { status, message }`: an HTTP failure, or a body starting with `ERROR` (`ERROR 50 :: NOTHING FOUND` comes with HTTP 200).
- `Http`: the request itself failed.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
