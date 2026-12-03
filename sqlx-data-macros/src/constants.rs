pub mod regex {
    use std::sync::LazyLock;

    /// Compiled regex for SQLx cast syntax removal - matches all SQLx override patterns:
    /// 'column!' (forced not-null), 'column?' (forced nullable), 'column: Type' (type override),
    /// 'column!: Type' (forced not-null + type), 'column?: Type' (forced nullable + type)
    /// Uses fancy_regex for proper backreference support
    /// ReDoS-safe version with explicit bounded patterns and flexible whitespace
    #[allow(clippy::expect_used)]
    pub static SQLX_CAST_CLEANER: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
        fancy_regex::Regex::new(
            r#"(['"`])([a-zA-Z_][a-zA-Z0-9_]{0,80})(?:[!?]|\s{0,10}:\s{0,10}[A-Za-z_][a-zA-Z0-9_<>:, ]{0,99}[!?]?|[!?]\s{0,10}:\s{0,10}[A-Za-z_][a-zA-Z0-9_<>:, ]{0,99}[!?]?)\1"#,
        )
        .expect("SQLx cast regex should be valid")
    });

    /// Compiled regex for alias pattern validation - matches {{alias_name}}
    #[allow(clippy::expect_used)]
    pub static ALIAS_PATTERN: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
        fancy_regex::Regex::new(r"\{\{([^}]+)\}\}").expect("Alias pattern regex should be valid")
    });
}

/// Pagination type names used throughout the system
pub mod pagination {
    /// Serial pagination type name
    pub const SERIAL: &str = "Serial";

    /// Slice pagination type name
    pub const SLICE: &str = "Slice";

    /// Cursor pagination type name
    pub const CURSOR: &str = "Cursor";

    /// All pagination type names as a slice
    pub const ALL_TYPES: &[&str] = &[SERIAL, SLICE, CURSOR];
}

#[cfg(test)]
mod tests {
    use super::regex::SQLX_CAST_CLEANER;

    #[test]
    fn test_sqlx_cast_regex_all_cases() {
        // Test all SQLx casting syntax patterns

        // 1. Type override only
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as 'col: String' FROM table")
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match(r#"SELECT foo as "col: u32" FROM table"#)
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as `col: i64` FROM table")
                .unwrap()
        );

        // 2. Forced not-null only
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as 'col!' FROM table")
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match(r#"SELECT foo as "col!" FROM table"#)
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as `col!` FROM table")
                .unwrap()
        );

        // 3. Forced nullable only
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as 'col?' FROM table")
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match(r#"SELECT foo as "col?" FROM table"#)
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as `col?` FROM table")
                .unwrap()
        );

        // 4. Forced not-null + type override
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as 'col!: String' FROM table")
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match(r#"SELECT foo as "col!: u32" FROM table"#)
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as `col!: i64` FROM table")
                .unwrap()
        );

        // 5. Forced nullable + type override
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as 'col?: String' FROM table")
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match(r#"SELECT foo as "col?: u32" FROM table"#)
                .unwrap()
        );
        assert!(
            SQLX_CAST_CLEANER
                .is_match("SELECT foo as `col?: i64` FROM table")
                .unwrap()
        );

        // Negative tests - should NOT match
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT '10:30:59' FROM table")
                .unwrap()
        ); // Time literal
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT 'http://example.com' FROM table")
                .unwrap()
        ); // URL
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT foo as normal_alias FROM table")
                .unwrap()
        ); // Normal alias
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT foo as 'normal_alias' FROM table")
                .unwrap()
        ); // Quoted normal alias
    }

    #[test]
    fn test_sqlx_cast_replacement() {
        // Test that replacement works correctly
        let sql = "SELECT LENGTH(name) as 'name_len: u8', email as 'email!' FROM users";
        let cleaned = SQLX_CAST_CLEANER.replace_all(sql, "$2");
        assert_eq!(
            cleaned,
            "SELECT LENGTH(name) as name_len, email as email FROM users"
        );

        let sql2 = "SELECT COUNT(*) as 'count!: u32' FROM table";
        let cleaned2 = SQLX_CAST_CLEANER.replace_all(sql2, "$2");
        assert_eq!(cleaned2, "SELECT COUNT(*) as count FROM table");

        // Test complex replacement
        let sql3 = "SELECT id as 'id!', name as 'name?: String', age FROM users";
        let cleaned3 = SQLX_CAST_CLEANER.replace_all(sql3, "$2");
        assert_eq!(cleaned3, "SELECT id as id, name as name, age FROM users");
    }

    #[test]
    fn test_sqlx_negative_cases() {
        // These should NOT be detected as SQLx casting
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT '10:30:59' FROM table")
                .unwrap()
        );
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT 'http://example.com:8080' FROM table")
                .unwrap()
        );
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT 'just_a_normal_alias' FROM table")
                .unwrap()
        );
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT ':invalid' FROM table")
                .unwrap()
        );
        assert!(
            !SQLX_CAST_CLEANER
                .is_match("SELECT 'no.casting' FROM table")
                .unwrap()
        );
    }

    #[test]
    fn test_redos_vulnerability() {
        use std::time::Instant;

        // Test input that could cause ReDoS - many repetitions without proper ending
        let malicious_input1 = "'".to_string() + &"a".repeat(50) + ":";
        let malicious_input2 = "'".to_string() + &"a".repeat(100) + ":";
        let malicious_input3 = "'".to_string() + &"a".repeat(200) + ":";
        let malicious_input4 = "'".to_string() + &"a".repeat(50) + "!:";

        // These should complete quickly (under 100ms)
        let start = Instant::now();
        let _result1 = SQLX_CAST_CLEANER.is_match(&malicious_input1).unwrap();
        let duration1 = start.elapsed();

        let start = Instant::now();
        let _result2 = SQLX_CAST_CLEANER.is_match(&malicious_input2).unwrap();
        let duration2 = start.elapsed();

        let start = Instant::now();
        let _result3 = SQLX_CAST_CLEANER.is_match(&malicious_input3).unwrap();
        let duration3 = start.elapsed();

        let start = Instant::now();
        let _result4 = SQLX_CAST_CLEANER.is_match(&malicious_input4).unwrap();
        let duration4 = start.elapsed();

        println!("ReDoS test results:");
        println!("Input 1 (50 chars + :): {:?}", duration1);
        println!("Input 2 (100 chars + :): {:?}", duration2);
        println!("Input 3 (200 chars + :): {:?}", duration3);
        println!("Input 4 (50 chars + !:): {:?}", duration4);

        // Check for exponential growth pattern (ReDoS indicator)
        if duration3.as_millis() > 1000 {
            panic!(
                "ReDoS vulnerability confirmed! 200 chars took: {:?}",
                duration3
            );
        }

        // Assert that regex completes in reasonable time (under 150ms for smaller inputs)
        assert!(
            duration1.as_millis() < 300,
            "ReDoS vulnerability detected! Duration: {:?}",
            duration1
        );
        assert!(
            duration4.as_millis() < 300,
            "Normal input should be fast! Duration: {:?}",
            duration4
        );
    }
}
