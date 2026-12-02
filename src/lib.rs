//! Semrush Analytics API client for Laravel for Rust: domain, keyword and backlink reports,
//! parsed from Semrush's `;`-separated CSV into rows.

use std::collections::BTreeMap;
use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};

/// Package config, read from `SEMRUSH_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemrushConfig {
    /// `SEMRUSH_API_KEY`.
    pub key: String,
    /// Default regional database. `SEMRUSH_DATABASE`, default `us`.
    pub database: String,
    /// `SEMRUSH_BASE_URL`, default `https://api.semrush.com`.
    pub base_url: String,
}

impl Default for SemrushConfig {
    fn default() -> Self {
        Self {
            key: String::new(),
            database: "us".into(),
            base_url: "https://api.semrush.com".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum SemrushError {
    /// Semrush answered with an error: an HTTP failure, or a body starting with `ERROR`
    /// (`ERROR 50 :: NOTHING FOUND`, which Semrush sends with HTTP 200).
    Api {
        status: u16,
        message: String,
    },
    Http(client::Error),
}

impl fmt::Display for SemrushError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Semrush request failed: {error}"),
        }
    }
}

impl std::error::Error for SemrushError {}

pub type Result<T> = std::result::Result<T, SemrushError>;

/// One report row: column name (as Semrush labels it, e.g. `Keyword`) → value.
pub type Row = BTreeMap<String, String>;

/// Backlink target type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    RootDomain,
    Domain,
    Url,
}

impl Target {
    fn as_str(self) -> &'static str {
        match self {
            Self::RootDomain => "root_domain",
            Self::Domain => "domain",
            Self::Url => "url",
        }
    }
}

/// Splits one `;`-separated line. Handles `"quoted"` fields with `""` and `\"` escapes.
fn split_line(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let field = fields.last_mut().expect("never empty");
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '\\' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            ';' if !quoted => fields.push(String::new()),
            _ => field.push(c),
        }
    }
    fields
}

/// Header line + rows → one map per row. Fewer than two lines → no rows.
#[must_use]
pub fn parse_csv(body: &str) -> Vec<Row> {
    let mut lines = body.lines().filter(|line| !line.trim().is_empty());
    let Some(headers) = lines.next().map(split_line) else {
        return Vec::new();
    };
    lines
        .map(|line| {
            let values = split_line(line);
            headers
                .iter()
                .enumerate()
                .map(|(i, header)| (header.clone(), values.get(i).cloned().unwrap_or_default()))
                .collect()
        })
        .collect()
}

/// Semrush Analytics API client.
#[derive(Debug, Clone, Default)]
pub struct Semrush {
    config: SemrushConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Semrush {
    #[must_use]
    pub fn new(config: SemrushConfig) -> Self {
        Self { config }
    }

    /// Runs any report. `query` holds `type`, `export_columns` and the report's own params;
    /// `key` and `export_escape` are added.
    pub async fn get(&self, query: &[(&str, String)]) -> Result<Vec<Row>> {
        let mut query = query.to_vec();
        query.push(("key", self.config.key.clone()));
        query.push(("export_escape", "1".into()));
        let response = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .get("/")
            .query(query)
            .send()
            .await
            .map_err(SemrushError::Http)?;
        let status = response.status().as_u16();
        let body = response.text().trim().to_owned();
        if response.failed() || body.starts_with("ERROR") {
            let message = if body.is_empty() {
                format!("Semrush API error (HTTP {status}).")
            } else {
                body
            };
            return Err(SemrushError::Api { status, message });
        }
        Ok(parse_csv(&body))
    }

    fn database<'a>(&'a self, database: Option<&'a str>) -> String {
        database.unwrap_or(&self.config.database).to_owned()
    }

    async fn report(
        &self,
        kind: &str,
        mut query: Vec<(&str, String)>,
        columns: &str,
        limit: Option<u32>,
    ) -> Result<Vec<Row>> {
        query.push(("type", kind.into()));
        query.push(("export_columns", columns.into()));
        if let Some(limit) = limit {
            query.push(("display_limit", limit.to_string()));
        }
        self.get(&query).await
    }

    /// Domain rank in every database.
    pub async fn domain_overview(&self, domain: &str) -> Result<Vec<Row>> {
        self.report(
            "domain_ranks",
            vec![("domain", domain.into())],
            "Db,Dn,Rk,Or,Ot,Oc,Ad,At,Ac",
            None,
        )
        .await
    }

    /// Organic keywords a domain ranks for.
    pub async fn domain_organic(
        &self,
        domain: &str,
        database: Option<&str>,
        limit: Option<u32>,
    ) -> Result<Vec<Row>> {
        let query = vec![
            ("domain", domain.into()),
            ("database", self.database(database)),
        ];
        self.report(
            "domain_organic",
            query,
            "Ph,Po,Pp,Pd,Nq,Cp,Ur,Tr,Tc,Co,Nr",
            limit,
        )
        .await
    }

    /// Organic competitors.
    pub async fn domain_competitors(
        &self,
        domain: &str,
        database: Option<&str>,
        limit: Option<u32>,
    ) -> Result<Vec<Row>> {
        let query = vec![
            ("domain", domain.into()),
            ("database", self.database(database)),
        ];
        self.report(
            "domain_organic_organic",
            query,
            "Dn,Cr,Np,Or,Ot,Oc,Ad",
            limit,
        )
        .await
    }

    /// Volume, CPC, competition and results of one phrase.
    pub async fn keyword_overview(&self, phrase: &str, database: Option<&str>) -> Result<Vec<Row>> {
        let query = vec![
            ("phrase", phrase.into()),
            ("database", self.database(database)),
        ];
        self.report("phrase_all", query, "Ph,Nq,Cp,Co,Nr", None)
            .await
    }

    pub async fn related_keywords(
        &self,
        phrase: &str,
        database: Option<&str>,
        limit: Option<u32>,
    ) -> Result<Vec<Row>> {
        let query = vec![
            ("phrase", phrase.into()),
            ("database", self.database(database)),
        ];
        self.report("phrase_related", query, "Ph,Nq,Cp,Co,Nr,Td", limit)
            .await
    }

    /// Keyword difficulty (0-100).
    pub async fn keyword_difficulty(
        &self,
        phrase: &str,
        database: Option<&str>,
    ) -> Result<Vec<Row>> {
        let query = vec![
            ("phrase", phrase.into()),
            ("database", self.database(database)),
        ];
        self.report("phrase_kdi", query, "Ph,Kd", None).await
    }

    pub async fn backlinks_overview(&self, target: &str, target_type: Target) -> Result<Vec<Row>> {
        let query = vec![
            ("type", "backlinks_overview".into()),
            ("target", target.into()),
            ("target_type", target_type.as_str().into()),
        ];
        self.get(&query).await
    }

    pub async fn backlinks(
        &self,
        target: &str,
        target_type: Target,
        limit: Option<u32>,
    ) -> Result<Vec<Row>> {
        let query = vec![
            ("target", target.into()),
            ("target_type", target_type.as_str().into()),
        ];
        self.report(
            "backlinks",
            query,
            "source_url,source_title,target_url,anchor",
            limit,
        )
        .await
    }
}

/// Reads `SEMRUSH_*` env vars and registers a shared [`Semrush`].
pub struct SemrushServiceProvider;

impl ServiceProvider for SemrushServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = SemrushConfig::default();
        let filled = |key: &str| env.get::<String>(key).filter(|v| !v.is_empty());
        config.set(SemrushConfig {
            key: filled("SEMRUSH_API_KEY").unwrap_or_default(),
            database: filled("SEMRUSH_DATABASE").unwrap_or(defaults.database),
            base_url: filled("SEMRUSH_BASE_URL").unwrap_or(defaults.base_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<SemrushConfig>().clone();
        app.instance(Semrush::new(config));
    }
}
