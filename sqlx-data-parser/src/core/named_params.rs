//! Resolve repository parameter names without rewriting other SQL tokens.

use super::ParserError;
use crate::constants::database::get_dialect;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, Tokenizer};
use std::collections::HashMap;

/// Returns the SQL and, for anonymous markers, the signature index of each bind.
pub fn resolve_named_parameters(
    sql: &str,
    parameters: &[&str],
) -> Result<(String, Option<Vec<usize>>), ParserError> {
    if !sql.contains('@') || parameters.is_empty() {
        return Ok((sql.to_owned(), None));
    }
    let tokens = Tokenizer::new(&get_dialect(), sql)
        .tokenize_with_location()
        .map_err(|e| ParserError::ParseSql(e.to_string()))?;
    let indices: HashMap<_, _> = parameters
        .iter()
        .enumerate()
        .map(|(i, &name)| (name, i))
        .collect();
    let mut positional = false;
    let mut binds = Vec::new();
    let mut output = String::with_capacity(sql.len());
    let mut copied = 0;

    // Token spans use character columns. Walk the original UTF-8 once, retaining
    // the exact spelling of literals, comments, whitespace and operators.
    let mut positions = source_positions(sql);
    for (i, token) in tokens.iter().enumerate() {
        if matches!(&token.token, Token::Placeholder(marker)
            if marker.starts_with('?') || marker.strip_prefix('$').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
        {
            positional = true;
        }

        let Some((name, start)) = named_token(token, tokens.get(i + 1)) else {
            continue;
        };
        let index = indices.get(name).copied().ok_or_else(|| {
            ParserError::Validation(format!(
                "Unknown named parameter @{name}. Available parameters: {}",
                parameters.join(", ")
            ))
        })?;
        let (_, byte) = positions
            .find(|(pos, _)| *pos == start)
            .ok_or_else(|| ParserError::error("Invalid parameter token span"))?;
        output.push_str(&sql[copied..byte]);
        if cfg!(feature = "mysql") {
            output.push('?');
        } else {
            output.push('$');
            output.push_str(&(index + 1).to_string());
        }
        binds.push(index);
        copied = byte + 1 + name.len();
    }

    if binds.is_empty() {
        return Ok((sql.to_owned(), None));
    }
    if positional {
        return Err(ParserError::error(
            "Use either @named parameters or positional placeholders in one query",
        ));
    }
    output.push_str(&sql[copied..]);
    Ok((output, cfg!(feature = "mysql").then_some(binds)))
}

pub(crate) fn source_positions(sql: &str) -> impl Iterator<Item = (Location, usize)> + '_ {
    sql.char_indices()
        .scan(Location::new(1, 1), |pos, (byte, ch)| {
            let start = *pos;
            if ch == '\n' {
                *pos = Location::new(pos.line + 1, 1);
            } else {
                pos.column += 1;
            }
            Some((start, byte))
        })
}

fn named_token<'a>(
    token: &'a TokenWithSpan,
    next: Option<&'a TokenWithSpan>,
) -> Option<(&'a str, Location)> {
    let word_name = || match &next?.token {
        Token::Word(word) if word.quote_style.is_none() => Some(word.value.as_str()),
        _ => None,
    };
    let (name, start) = match &token.token {
        // MySQL includes the sigil in the word. PostgreSQL and SQLite split it.
        Token::Word(word) if word.quote_style.is_none() => {
            (word.value.strip_prefix('@')?, token.span.start)
        }
        Token::AtSign => (word_name()?, token.span.start),
        // PostgreSQL groups a comparison and adjacent sigil as one operator.
        Token::CustomBinaryOperator(op) if matches!(op.as_str(), "<=@" | ">=@" | "<>@" | "!=@") => {
            (
                word_name()?,
                Location::new(token.span.end.line, token.span.end.column - 1),
            )
        }
        _ => return None,
    };
    (name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    .then_some((name, start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_source_and_maps_repeated_names() {
        let sql = "SELECT 'é @ignored ?', \"@quoted\" /* @comment $1 */\nFROM t WHERE a=@second AND b=@first OR c=@second -- @ignored";
        let (actual, order) = resolve_named_parameters(sql, &["first", "second"]).unwrap();
        let expected = if cfg!(feature = "mysql") {
            sql.replace("@second", "?").replace("@first", "?")
        } else {
            sql.replace("@second", "$2").replace("@first", "$1")
        };
        assert_eq!(actual, expected);
        assert_eq!(order, cfg!(feature = "mysql").then_some(vec![1, 0, 1]));
        assert!(
            resolve_named_parameters("SELECT @missing", &["first"])
                .unwrap_err()
                .to_string()
                .contains("@missing")
        );
    }

    #[test]
    fn rejects_mixed_markers_in_either_order() {
        let native = if cfg!(feature = "mysql") { "?" } else { "$1" };
        for sql in [
            format!("SELECT @name, {native}"),
            format!("SELECT {native}, @name"),
        ] {
            assert!(
                resolve_named_parameters(&sql, &["name"])
                    .unwrap_err()
                    .to_string()
                    .contains("either")
            );
        }
        assert_eq!(
            resolve_named_parameters("SELECT 'literal @name', ?", &["name"]).unwrap(),
            ("SELECT 'literal @name', ?".into(), None)
        );
    }

    #[cfg(feature = "postgres")]
    #[test]
    fn preserves_postgres_operators_and_dollar_quoted_strings() {
        let sql = "SELECT tags ? @key, tags @> @value, tags <@other, @@ to_tsquery('a'), $q$ @ignored $1 $q$";
        assert_eq!(
            resolve_named_parameters(sql, &["key", "value"]).unwrap().0,
            sql.replace("@key", "$1").replace("@value", "$2")
        );
    }

    #[cfg(feature = "mysql")]
    #[test]
    fn preserves_mysql_variables_and_backticks() {
        let sql = "SELECT @@version, `@quoted`, @name # @unused ?";
        assert_eq!(
            resolve_named_parameters(sql, &["name"]).unwrap().0,
            sql.replace("@name", "?")
        );
        assert_eq!(
            resolve_named_parameters("SELECT @session_var", &[])
                .unwrap()
                .0,
            "SELECT @session_var"
        );
    }
}
