#![cfg(any(feature = "sqlite", feature = "postgres", feature = "mysql"))]

//! Runtime validation module for dynamic SQL generation
//!
//! Shared checks for repository methods and direct calls to the SQL builder.

use super::error::{Result, SqlxError};
use crate::constants::database::get_dialect;
use sqlparser::{
    ast::Expr,
    parser::Parser,
    tokenizer::{Token, Tokenizer},
};
use sqlx_data_params::{Pagination, Params};

/// Maximum number of cursor fields allowed to prevent DoS attacks
/// This limit helps mitigate risks associated with excessively large
/// cursor payloads that could lead to performance degradation.
const MAX_CURSOR_FIELDS: usize = 10;

fn is_column_name(field: &str) -> bool {
    use sqlparser::keywords::ALL_KEYWORDS;

    // Ordinary, non-keyword identifiers need no parser or allocation.
    if field.split('.').all(|part| {
        let mut bytes = part.bytes();
        matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
            && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && ALL_KEYWORDS
                .binary_search_by(|keyword| {
                    keyword
                        .bytes()
                        .cmp(part.bytes().map(|b| b.to_ascii_uppercase()))
                })
                .is_err()
    }) {
        return true;
    }

    if field.contains('\0') || (cfg!(feature = "mysql") && field.contains('\\')) {
        return false;
    }
    let dialect = get_dialect();
    let Ok(tokens) = Tokenizer::new(&dialect, field).tokenize() else {
        return false;
    };
    // Only give the expression parser a qualified name. In particular, comments
    // (whitespace tokens) must never reach the generated SQL.
    if tokens.len() % 2 != 1 || !tokens.iter().enumerate().all(|(i, token)| {
        if i % 2 == 1 { return *token == Token::Period; }
        matches!(token, Token::Word(word) if !cfg!(feature = "mysql") || matches!(word.quote_style, None | Some('`')))
    }) {
        return false;
    }
    matches!(
        Parser::new(&dialect).with_tokens(tokens).parse_expr(),
        Ok(Expr::Identifier(_) | Expr::CompoundIdentifier(_))
    )
}

/// Validate dynamic field names and pagination before generating SQL.
pub fn validate_fields(params: &Params) -> Result<()> {
    if let Some(sort) = &params.sort_by {
        sort.validate_fields().map_err(|msg| {
            SqlxError::InvalidArgument(format!("Sort validation failed: {msg}"))
        })?;
    }

    let sort_fields = params
        .sort_by
        .iter()
        .flat_map(|sort| sort.sorts().iter().map(|field| field.field.as_str()));
    for field in params.filter_and_search_fields().chain(sort_fields) {
        if !is_column_name(field) {
            return Err(SqlxError::InvalidArgument(format!(
                "Expected a column name, got {field:?}"
            )));
        }
    }

    if let Some(Pagination::Cursor(cursor_params)) = &params.pagination {
        if let Some(error) = cursor_params.error() {
            return Err(SqlxError::InvalidArgument(format!("Cursor decode failed: {error}")));
        }
        if cursor_params.values().len() > MAX_CURSOR_FIELDS {
            return Err(SqlxError::InvalidArgument(format!(
                "Cursor too large: {} fields (max {})",
                cursor_params.values().len(),
                MAX_CURSOR_FIELDS
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx_data_params::{CursorDirection, CursorParams, FilterValue, IntoParams, ParamsBuilder};

    #[test]
    fn sorting_accepts_column_names_and_rejects_expressions() {
        for (field, valid) in [("users.name", true), ("LOWER(name)", false)] {
            let params = sqlx_data_params::SortingParams::new()
                .asc(field.to_owned())
                .into_params();
            let result = crate::build_dynamic_sql("SELECT name FROM users", &params, vec![]);
            assert_eq!(result.is_ok(), valid, "{field}");
        }
    }

    #[test]
    fn test_validate_fields_with_safe_sorts() {
        let params = ParamsBuilder::new()
            .sort()
            .asc("id")
            .desc("name")
            .done()
            .build();

        // Should pass without error (no unsafe fields)
        assert!(validate_fields(&params).is_ok());
    }

    #[test]
    fn test_validate_fields_with_valid_unsafe_sorts() {
        let params = ParamsBuilder::new()
            .sort()
            .with_allowed_columns(&["id", "name", "email"])
            .asc_unsafe("name".to_string())
            .desc_unsafe("id".to_string())
            .done()
            .build();

        // Should pass (unsafe fields are in whitelist)
        assert!(validate_fields(&params).is_ok());
    }

    #[test]
    fn test_validate_fields_with_invalid_unsafe_sorts() {
        let params = ParamsBuilder::new()
            .sort()
            .with_allowed_columns(&["id", "name"])
            .asc_unsafe("malicious_field".to_string()) // Not in whitelist
            .done()
            .build();

        // Should fail (unsafe field not in whitelist)
        let result = validate_fields(&params);
        assert!(result.is_err());

        let error_msg = result.unwrap_err().to_string();
        assert!(error_msg.contains("Sort validation failed"));
        assert!(error_msg.contains("malicious_field"));
    }

    #[test]
    fn test_validate_fields_with_no_sorts() {
        let params = ParamsBuilder::new()
            .filter()
            .eq("name", "test".to_string())
            .done()
            .build();

        // Should pass (no sorts to validate)
        assert!(validate_fields(&params).is_ok());
    }

    #[test]
    fn test_validate_fields_with_mixed_safe_unsafe() {
        let params = ParamsBuilder::new()
            .sort()
            .asc("id") // safe
            .with_allowed_columns(&["name", "email"])
            .desc_unsafe("name".to_string()) // unsafe but valid
            .done()
            .build();

        // Should pass (unsafe field is in whitelist)
        assert!(validate_fields(&params).is_ok());
    }

    #[test]
    fn test_validate_fields_with_valid_cursor() {
        // Create cursor with few fields (under limit)
        let values = vec![
            FilterValue::Int(1),
            FilterValue::String("test".into()),
            FilterValue::Int(100),
        ];
        let cursor_params = CursorParams::from_values(values, CursorDirection::After);

        let params = cursor_params.into_params();

        // Should pass (cursor under field limit)
        assert!(validate_fields(&params).is_ok());
    }

    #[test]
    fn test_validate_fields_with_oversized_cursor() {
        // Create cursor with too many fields (over limit)
        let values = (0..15) // More than MAX_CURSOR_FIELDS (10)
            .map(|i| FilterValue::Int(i))
            .collect();
        let cursor_params = CursorParams::from_values(values, CursorDirection::After);

        let params = cursor_params.into_params();

        // Should fail (cursor exceeds field limit)
        let result = validate_fields(&params);
        assert!(result.is_err());

        let error_msg = result.unwrap_err().to_string();
        assert!(error_msg.contains("Cursor too large"));
        assert!(error_msg.contains("15 fields"));
        assert!(error_msg.contains("max 10"));

        // Should fail (cursor exceeds field limit)
        let result = validate_fields(&params);
        assert!(result.is_err());

        let error_msg = result.unwrap_err().to_string();
        assert!(error_msg.contains("Cursor too large"));
        assert!(error_msg.contains("15 fields"));
        assert!(error_msg.contains("max 10"));
    }

    #[test]
    fn test_validate_fields_with_cursor_at_limit() {
        // Create cursor with exactly the maximum allowed fields
        let values = (0..MAX_CURSOR_FIELDS)
            .map(|i| FilterValue::Int(i as i64))
            .collect();
        let cursor_params = CursorParams::from_values(values, CursorDirection::After);

        let params = cursor_params.into_params();

        // Should pass (cursor at exact limit)
        assert!(validate_fields(&params).is_ok());
    }

    #[test]
    fn test_validate_fields_with_empty_cursor() {
        // Create cursor with no fields
        let cursor_params = CursorParams::from_values(vec![], CursorDirection::After);

        let params = cursor_params.into_params();

        // Should pass (empty cursor is valid)
        assert!(validate_fields(&params).is_ok());

        // Should pass (empty cursor is valid)
        assert!(validate_fields(&params).is_ok());
    }

    #[test]
    fn test_decode_rejects_oversized_cursor() {
        // Create a cursor that would decode to more than MAX_CURSOR_FIELDS
        let oversized_values = (0..20) // More than MAX_CURSOR_FIELDS (10)
            .map(|i| FilterValue::Int(i))
            .collect();

        // This simulates what happens when next_cursor/prev_cursor decodes a cursor
        // The decoded values get converted to CursorParams and then validated
        let cursor_params = CursorParams::from_values(oversized_values, CursorDirection::After);

        let params = cursor_params.into_params();

        // Should fail during validation (oversized cursor from decode)
        let result = validate_fields(&params);
        assert!(result.is_err());

        let error_msg = result.unwrap_err().to_string();
        assert!(error_msg.contains("Cursor too large"));
        assert!(error_msg.contains("20 fields"));
        assert!(error_msg.contains("max 10"));
    }
}
