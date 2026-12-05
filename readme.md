# sqlx-data

Put SQL on a Rust trait method. Call it like any other method.

```rust
#[repo]
trait Users {
    #[dml("SELECT id, name FROM users WHERE id = @id")]
    async fn find(&self, id: i64) -> Result<Option<User>>;
}
```

```rust
let user = users.find(42).await?;
```

`@id` binds the argument. `Option<User>` asks SQLx for an optional row. Your repository supplies the pool through `get_pool()`, so callers only pass the ID. Works with PostgreSQL, MySQL, and SQLite.

[SQLite starter](examples/hello-world) · [Axum CRUD example](examples/axum-crud-api) · [API docs](https://docs.rs/sqlx-data)

## Features

- **Checked SQL.** SQLx checks your base query against your schema at build time. Use `unchecked` on a method when you need runtime checking.
- **Named parameters.** Use `@name` anywhere a value belongs, including more than once. Native positional placeholders work too. [Binding examples](test-integration-sqlite/tests/parameter_naming_test.rs)
- **Typed results.** Return a scalar, struct, tuple, `Option<T>`, or `Vec<T>`. Return a stream to read rows as they arrive. [Tuples](test-integration-sqlite/tests/tuple_test.rs) · [Streams](test-integration-sqlite/tests/stream_basic_test.rs)
- **Pagination, filters, and sorting.** Add them to a base query. Choose numbered pages with totals, offset slices, or cursor tokens. [Cursor examples](test-integration-sqlite/tests/pagination_cursor_test.rs)
- **Batch writes and transactions.** Insert a collection of tuples in one statement. Pass an existing transaction when several writes belong together. [Batches](test-integration-sqlite/tests/insert_batch_test.rs) · [Executor variants](test-integration-sqlite/tests/generate_versions_test.rs)
- **Reusable SQL.** Keep longer queries in `.sql` files, share column lists with aliases, or apply a scope across repository methods. [SQL files](test-integration-sqlite/tests/file_based_test.rs) · [Aliases](test-integration-sqlite/tests/alias_test.rs) · [Scopes](test-integration-sqlite/tests/scope_test.rs)
- **JSON and other database types.** Bind a serializable struct with `#[dml("...", json)]`. Feature flags cover types such as UUIDs and dates. [JSON writes](test-integration-postgresql/tests/insert_json_test.rs) · [Feature flags](sqlx-data/Cargo.toml)
- **Inspectable methods.** Hover over a method to see its generated implementation. You can override `find` and still call `find_query` inside it. [Hover demo](resources/hover_to_inspect.gif) · [Tracing examples](test-integration-sqlite/tests/tracing_test.rs)

## Examples

### Page through a filtered list

Start with the rows you want. Returning `Serial<User>` gives you both the page and the total matching count.

```rust
#[dml("SELECT id, name FROM users ORDER BY id")]
async fn list(&self, params: impl IntoParams) -> Result<Serial<User>>;
```

```rust
let params = ParamsBuilder::new()
    .filter().like("name", "Ada%").done()
    .serial().page(1, 20).done()
    .build();

let page = users.list(params).await?;
println!("Matches: {}", page.total_items);
```

For a “load more” button, use `Slice<User>` and read `has_next`. For a feed, use `Cursor<User>` with a stable sort and a unique tie-breaker.

### Insert several rows

Write the `VALUES` clause once. Each tuple supplies one row. This SQLite example returns the new IDs.

```rust
#[dml("INSERT INTO users (name, email) VALUES (?, ?) RETURNING id")]
async fn invite(&self, rows: Vec<(String, String)>) -> Result<Vec<i64>>;
```

### Stream a result set

A regular `fn` returning a stream lets the caller process each row as it arrives.

```rust
#[dml("SELECT id, name FROM users ORDER BY id")]
fn export(&self) -> impl Stream<Item = Result<User>> + Send;
```

## Try it

With Rust 1.94+ installed, run the SQLite example from this checkout:

```sh
DATABASE_URL=sqlite::memory: cargo run -p hello-world
```

To use this checkout from a sibling app, add these entries under `[dependencies]`. Pick one backend for both crates.

```toml
sqlx-data = { path = "../sqlx-data/sqlx-data", features = ["sqlite"] }
sqlx = { version = "0.9", features = ["sqlite", "macros", "runtime-tokio"] }
```

For queries that use tables, point `DATABASE_URL` at a database with your migrations applied. For offline builds, run `cargo sqlx prepare` against that database, commit the `.sqlx` directory, and set `SQLX_OFFLINE=true`.

[Contributing](CONTRIBUTING.md) · [MIT license](LICENSE)
