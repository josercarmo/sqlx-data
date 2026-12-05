# sqlx-data

Write a SQL query on a Rust trait method. The return type tells `sqlx-data` whether to fetch one row, return a stream, or paginate the results. The generated method uses your SQLx pool or transaction.

Take an issue tracker. To list one project's issues, write the query once and return `Serial<Issue>`. The repository fetches the requested page and counts all matching issues.

```rust
use sqlx_data::{dml, repo, IntoParams, Pool, QueryResult, Result, Serial, SerialParams};

#[derive(sqlx::FromRow)]
struct Issue {
    id: i64,
    title: String,
}

#[repo]
trait Issues {
    #[dml("INSERT INTO issues (project, title) VALUES (@project, @title)")]
    async fn open(&self, project: &str, title: &str) -> Result<QueryResult>;

    #[dml("SELECT id, title FROM issues WHERE project = @project ORDER BY id")]
    async fn list(&self, project: String, params: impl IntoParams) -> Result<Serial<Issue>>;
}

struct Tracker(Pool);

impl Issues for Tracker {
    fn get_pool(&self) -> &Pool {
        &self.0
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let tracker = Tracker(Pool::connect("sqlite:issues.db").await?);
    tracker.open("cli", "Print the filename on parse errors").await?;

    let page = tracker.list("cli".into(), SerialParams::new(1, 20)).await?;
    println!("cli issues: {}", page.total_items);
    for issue in page.data {
        println!("#{} {}", issue.id, issue.title);
    }
    Ok(())
}
```

## Run it with SQLite

This checkout uses Rust 1.94+ and SQLx 0.9. From the repository root, create a sibling application with `cargo new --bin ../issue-tracker`, then `cd ../issue-tracker`. Put the code above in `src/main.rs` and add these entries under `[dependencies]` in `Cargo.toml`.

```toml
sqlx-data = { path = "../sqlx-data/sqlx-data", features = ["sqlite"] }
sqlx = { version = "0.9", features = ["sqlite", "macros", "runtime-tokio"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

SQLx checks the queries against the schema at compile time. Create the table before the first build.

```sh
sqlite3 issues.db 'CREATE TABLE issues (id INTEGER PRIMARY KEY, project TEXT NOT NULL, title TEXT NOT NULL)'
DATABASE_URL=sqlite:issues.db cargo run
```

A fresh database gives this output.

```text
cli issues: 1
#1 Print the filename on parse errors
```

Choose one of `sqlite`, `postgres`, or `mysql` per build. Named parameters like `@project` work on all three and can repeat within a query. You can also use the backend's positional placeholders. Pick one style per query.

For builds without a database, run `cargo sqlx prepare` against your development schema, commit the resulting `.sqlx` metadata, and build with `SQLX_OFFLINE=true`. An individual method can opt out of SQLx's build-time query check with `#[dml("...", unchecked)]`.

## When a list grows

The same `list` method can take a filter. Here's the first page of CLI issues whose titles contain “parse”.

```rust
let params = sqlx_data::ParamsBuilder::new()
    .filter().like("title", "%parse%").done()
    .serial().page(1, 20).done()
    .build();
let page = tracker.list("cli".into(), params).await?;
```

| Return type | When to use it |
| --- | --- |
| `Serial<T>` | Numbered pages that show the total number of matches. |
| `Slice<T>` | Offset-based pages when the caller only needs to know whether another page exists. |
| `Cursor<T>` | A feed that resumes from a token. Use a stable sort with a unique tie-breaker, such as `id`. |

For user-supplied filter and search fields, call `params.validate_allowed_fields(&["title"])` with the columns your endpoint exposes. The [cursor tests](test-integration-sqlite/tests/pagination_cursor_test.rs) show how to fetch the next page and navigate back.

## Beyond the first query

- **Transactions.** Pass a transaction to a repository method, or use `#[generate_versions(pool, tx)]` to generate executor-specific variants. [Executor examples](test-integration-sqlite/tests/generate_versions_test.rs)
- **Batch inserts.** Write one `VALUES` row and pass a collection of tuples. The macro expands the row for each tuple and preserves the upsert and `RETURNING` clauses. [Batch examples](test-integration-sqlite/tests/insert_batch_test.rs)
- **Streaming.** Return `impl Stream<Item = Result<T>>` from a regular `fn` to consume rows as they arrive. [Stream examples](test-integration-sqlite/tests/stream_basic_test.rs)
- **Longer SQL.** Move a query into a `.sql` file with `#[dml(file = "...")]`. For fragments shared by several methods, use a repository alias. [SQL files](test-integration-sqlite/tests/file_based_test.rs) · [Aliases](test-integration-sqlite/tests/alias_test.rs)

To see what the macro wrote, hover over a repository method in your editor. Each method also has a generated counterpart, such as `list_query`, that you can call from an override. [Hover demo](resources/hover_to_inspect.gif)

The [Axum example](examples/axum-crud-api) wires a PostgreSQL repository into HTTP handlers. The [contributing guide](CONTRIBUTING.md) has the database setup for running the test suites.

[Published crate](https://crates.io/crates/sqlx-data) · [Release docs](https://docs.rs/sqlx-data) · [MIT license](LICENSE)
