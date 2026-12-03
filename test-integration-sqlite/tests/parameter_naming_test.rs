use futures::{Stream, TryStreamExt};
use sqlx_data::{Pool, dml};
use sqlx_data::{Serial, SerialParams};

// User model for tests
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub age: u8,
}

// Test trait with named parameters
#[sqlx_data::repo]
trait NamedParamRepo {
    // Basic named parameter usage
    #[dml("SELECT id, name, email, age as 'age: u8' FROM users WHERE name = @name")]
    async fn find_by_name(&self, name: String) -> Result<Vec<User>, sqlx::Error>;

    // Multiple named parameters
    #[dml(
        "SELECT id, name, email, age as 'age: u8' FROM users WHERE age > @min_age AND name LIKE @name_pattern"
    )]
    async fn find_by_age_and_name(
        &self,
        min_age: u8,
        name_pattern: String,
    ) -> Result<Vec<User>, sqlx::Error>;

    // Named parameters out of order (should work)
    #[dml(
        "SELECT id as 'id!', name, email, age as 'age: u8' FROM users WHERE email = @email AND age = @age"
    )]
    async fn find_by_email_and_age(&self, age: u8, email: String)
    -> Result<Vec<User>, sqlx::Error>;

    // Native positional query
    #[dml("SELECT id, name, email, age as 'age: u8' FROM users WHERE id = $1")]
    async fn find_by_id_positional(&self, id: i64) -> Result<Option<User>, sqlx::Error>;

    // Repeated named parameter
    #[dml(
        "SELECT id, name, email, age as 'age: u8' FROM users WHERE (name = @name OR email = @name) AND age > @min_age"
    )]
    async fn find_by_name_or_email(
        &self,
        name: String,
        min_age: u8,
    ) -> Result<Vec<User>, sqlx::Error>;

    #[dml(
        "SELECT name FROM users WHERE (email = @term OR name = @term) AND age > @age",
        unchecked
    )]
    async fn unchecked_names(&self, age: u8, term: String) -> sqlx_data::Result<Vec<String>>;

    #[dml("SELECT name FROM users WHERE (email = @term OR name = @term) AND age > @age")]
    fn stream_names(&self, age: u8, term: String) -> impl Stream<Item = sqlx_data::Result<String>>;

    #[dml(
        "SELECT id, name, email, age as 'age: u8' FROM users WHERE (email = @term OR name = @term) AND age > @age"
    )]
    async fn page_names(
        &self,
        age: u8,
        term: String,
        params: SerialParams,
    ) -> sqlx_data::Result<Serial<User>>;
}

// Test implementation
pub struct TestNamedParamApp {
    pool: Pool,
}

impl NamedParamRepo for TestNamedParamApp {
    fn get_pool(&self) -> &Pool {
        &self.pool
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(
        migrations = "tests/migrations",
        fixtures(path = "fixtures", scripts("users"))
    )]
    async fn test_named_parameters_compile(pool: Pool) {
        // This test verifies that named parameters compile correctly
        let _repo = TestNamedParamApp { pool };

        // If we reach here, named parameters are working
        assert!(true);
    }

    #[sqlx::test(
        migrations = "tests/migrations",
        fixtures(path = "fixtures", scripts("users"))
    )]
    async fn test_named_parameters_functionality(pool: Pool) {
        let repo = TestNamedParamApp { pool };

        // Test single named parameter
        let users = repo.find_by_name("Alice".to_string()).await.unwrap();
        assert!(!users.is_empty());
        assert!(users.iter().any(|u| u.name == "Alice"));

        // Test multiple named parameters
        let users = repo
            .find_by_age_and_name(20, "%li%".to_string())
            .await
            .unwrap();
        assert!(!users.is_empty());

        // Test parameters out of order
        let users = repo
            .find_by_email_and_age(25, "bob@example.com".to_string())
            .await
            .unwrap();
        assert!(!users.is_empty());
        assert!(users.iter().any(|u| u.name == "Bob"));

        // Test positional parameters still work
        let user = repo.find_by_id_positional(1).await.unwrap();
        assert!(user.is_some());
        assert_eq!(user.unwrap().name, "Alice");

        // Test repeated named parameter
        let users = repo
            .find_by_name_or_email("Alice".to_string(), 20)
            .await
            .unwrap();
        assert!(!users.is_empty());
        assert!(users.iter().any(|u| u.name == "Alice"));
        assert_eq!(
            repo.unchecked_names(20, "Alice".into()).await.unwrap(),
            ["Alice"]
        );
        assert_eq!(
            repo.stream_names(20, "Alice".into())
                .try_collect::<Vec<_>>()
                .await
                .unwrap(),
            ["Alice"]
        );
        let page = repo
            .page_names(20, "Alice".into(), SerialParams::new(1, 5))
            .await
            .unwrap();
        assert_eq!(page.total_items, 1);
        assert_eq!(page.data[0].name, "Alice");
    }
}
