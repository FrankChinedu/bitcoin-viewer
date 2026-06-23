// SQLite-backed TTL cache for expensive RPC calls.
//
// WHY a cache at all?
// Some Bitcoin RPC calls are slow even with indexes enabled:
//   - gettxoutsetinfo: can take seconds even with coinstatsindex
//   - scantxoutset: can take minutes
// The dashboard shouldn't make users wait on every page load.
// We cache the result and serve it instantly until it goes stale.
//
// WHY SQLite over an in-memory HashMap?
// SQLite survives server restarts. If you restart the Rust process, an
// in-memory cache is gone and the next request triggers a slow RPC call again.
// SQLite persists to disk — the cache survives restarts transparently.
//
// WHY NOT Redis or Postgres?
// This is a single-user local app. SQLite is zero-config and needs no
// separate process. It's the right tool at this scale.
use anyhow::Result;
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use std::time::{SystemTime, UNIX_EPOCH};

// Cache is Clone because SqlitePool is internally Arc-backed.
// Cloning a SqlitePool just increments a reference count — it does NOT
// open a new connection. AppState clones this cheaply on every request.
#[derive(Clone)]
pub struct Cache {
    pool: SqlitePool,
}

impl Cache {
    pub async fn new() -> Result<Self> {
        // ?mode=rwc = read/write, create if missing.
        // The file lands in the working directory (backend/) when running
        // with `cargo run`. It is gitignored via *.db in .gitignore.
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect("sqlite:cache.db?mode=rwc")
            .await?;

        // Create the table on first run. IF NOT EXISTS means this is
        // safe to call every startup — it's a no-op if the table already exists.
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS cache (
                key        TEXT    PRIMARY KEY,
                value      TEXT    NOT NULL,
                -- Unix timestamp (seconds) of when this entry was stored.
                cached_at  INTEGER NOT NULL
            )",
        )
        .execute(&pool)
        .await?;

        Ok(Self { pool })
    }

    // Returns the cached value if it exists AND was stored within `ttl_secs` seconds.
    // Returns None on cache miss (key absent or expired).
    pub async fn get(&self, key: &str, ttl_secs: u64) -> Result<Option<String>> {
        let now = now_secs()?;
        // Entries older than (now - ttl) are treated as expired.
        // We cast to i64 because SQLite stores integers as signed.
        let min_cached_at = (now - ttl_secs) as i64;

        // fetch_optional returns Some(row) if found, None if no rows matched.
        // WHY query_as with a tuple? sqlx maps each SELECT column to a tuple
        // field positionally. One column → one-element tuple (String,).
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT value FROM cache WHERE key = ? AND cached_at > ?",
        )
        .bind(key)
        .bind(min_cached_at)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|(v,)| v))
    }

    // Store or overwrite a cache entry with the current timestamp.
    pub async fn set(&self, key: &str, value: &str) -> Result<()> {
        let now = now_secs()? as i64;

        // INSERT OR REPLACE = upsert. If the key already exists, the old row
        // is deleted and replaced — effectively updating cached_at to now.
        sqlx::query(
            "INSERT OR REPLACE INTO cache (key, value, cached_at) VALUES (?, ?, ?)",
        )
        .bind(key)
        .bind(value)
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

// WHY a helper? SystemTime::now() returns a Result, and we need unix seconds
// in two places. One small function keeps the conversion readable.
fn now_secs() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
