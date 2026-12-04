use futures::{Stream, StreamExt};
use sqlx_data::{Error, Pool, Result, dml, repo};
use std::collections::BTreeMap;

// JSON object keys must be strings. A nonempty map with tuple keys fails to serialize.
type Payload = BTreeMap<(i32, i32), String>;

#[repo]
trait JsonWrites {
    #[dml(
        "INSERT INTO events (payload) VALUES ($1) RETURNING id",
        json,
        unchecked
    )]
    async fn insert(&self, payload: Option<Payload>) -> Result<i64>;

    #[dml(
        "INSERT INTO events (payload) VALUES ($1) RETURNING id",
        json,
        unchecked
    )]
    fn stream_ids(&self, payload: Payload) -> impl Stream<Item = Result<i64>> + Send;
}

struct App(Pool);

impl JsonWrites for App {
    fn get_pool(&self) -> &Pool {
        &self.0
    }
}

#[tokio::test]
async fn json_errors_reach_the_caller_before_execution() {
    let pool = Pool::connect_lazy("postgres://localhost/test").unwrap();
    pool.close().await;
    let app = App(pool);
    let invalid = Payload::from([((1, 2), "invalid key".into())]);

    assert!(matches!(
        app.insert(Some(invalid.clone())).await,
        Err(Error::Encode(_))
    ));
    let stream = app.stream_ids(invalid);
    futures::pin_mut!(stream);
    assert!(matches!(stream.next().await, Some(Err(Error::Encode(_)))));
    assert!(stream.next().await.is_none());

    assert!(matches!(app.insert(None).await, Err(Error::PoolClosed)));
    assert!(matches!(
        app.insert(Some(Payload::new())).await,
        Err(Error::PoolClosed)
    ));
}
