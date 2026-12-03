/// Get the placeholder prefix for the current database
/// Returns "$" for PostgreSQL/SQLite and "?" for MySQL
#[inline]
pub fn placeholder_prefix() -> &'static str {
    #[cfg(feature = "mysql")]
    {
        "?"
    }
    #[cfg(any(feature = "postgres", feature = "sqlite"))]
    {
        "$"
    }
    #[cfg(not(any(feature = "sqlite", feature = "postgres", feature = "mysql")))]
    {
        "$"
    }
}

/// Compose independent predicates without changing their precedence when rendered as SQL.
pub fn grouped_and(
    left: sqlparser::ast::Expr,
    right: sqlparser::ast::Expr,
) -> sqlparser::ast::Expr {
    use sqlparser::ast::{BinaryOperator, Expr};

    let group = |expr| match expr {
        Expr::BinaryOp {
            op: BinaryOperator::Or | BinaryOperator::Xor,
            ..
        } => Expr::Nested(Box::new(expr)),
        _ => expr,
    };
    Expr::BinaryOp {
        left: Box::new(group(left)),
        op: BinaryOperator::And,
        right: Box::new(group(right)),
    }
}
