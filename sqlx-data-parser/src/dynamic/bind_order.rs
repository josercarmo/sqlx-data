//! Track parameter identity across SQL transformations that insert or remove predicates.
use super::builder::BuiltSql;
use super::error::{Result, SqlxError};
use crate::constants::database::get_dialect;
use crate::named_params::source_positions;
use sqlparser::tokenizer::{Token, Tokenizer};
use sqlx_data_params::FilterValue;
use std::{borrow::Cow, sync::Arc};

fn map_markers(
    sql: &str,
    mut replacement: impl FnMut(&str) -> Result<String>,
) -> Result<Cow<'_, str>> {
    let tokens = Tokenizer::new(&get_dialect(), sql)
        .tokenize_with_location()
        .map_err(|err| SqlxError::protocol(err.to_string()))?;
    let mut positions = source_positions(sql);
    let mut output = String::new();
    let mut copied = 0;
    for token in tokens {
        let Token::Placeholder(marker) = token.token else {
            continue;
        };
        let new = replacement(&marker)?;
        if new == marker {
            continue;
        }
        let (_, byte) = positions
            .find(|(location, _)| *location == token.span.start)
            .ok_or_else(|| SqlxError::protocol("Invalid bind marker span"))?;
        output.push_str(&sql[copied..byte]);
        output.push_str(&new);
        copied = byte + marker.len();
    }
    if copied == 0 {
        Ok(Cow::Borrowed(sql))
    } else {
        output.push_str(&sql[copied..]);
        Ok(Cow::Owned(output))
    }
}

fn number(marker: &str) -> Result<usize> {
    marker[1..]
        .parse::<usize>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| SqlxError::protocol(format!("Expected numbered bind marker, got {marker}")))
}

/// Give anonymous markers an identity before mutating the AST.
pub(super) fn number_anonymous(sql: &str) -> Result<Cow<'_, str>> {
    if cfg!(feature = "postgres") || !sql.contains('?') {
        return Ok(Cow::Borrowed(sql));
    }
    let mut highest = 0usize;
    map_markers(sql, |marker| {
        if marker == "?" {
            highest = highest
                .checked_add(1)
                .ok_or_else(|| SqlxError::protocol("Bind index overflow"))?;
            Ok(format!("?{highest}"))
        } else if cfg!(feature = "mysql") {
            Err(SqlxError::protocol(
                "MySQL positional markers must be anonymous",
            ))
        } else {
            highest = highest.max(number(marker)?);
            Ok(marker.to_owned())
        }
    })
}

/// Rebuild the argument list for the markers that survived, in final SQL order.
pub(super) fn finish(sql: Arc<String>, values: Vec<FilterValue>) -> Result<BuiltSql> {
    if values.is_empty() {
        return Ok(BuiltSql {
            sql,
            bind_values: values,
        });
    }
    let mut slots: Vec<_> = values.into_iter().map(Some).collect();
    let mut assigned = vec![0; slots.len()];
    let mut bind_values = Vec::with_capacity(slots.len());
    let rendered = map_markers(&sql, |marker| {
        let i = number(marker)? - 1;
        let slot = slots
            .get_mut(i)
            .ok_or_else(|| SqlxError::protocol(format!("Missing value for {marker}")))?;
        if let Some(value) = slot.take() {
            bind_values.push(value);
            assigned[i] = bind_values.len();
        } else if cfg!(feature = "mysql") {
            return Err(SqlxError::protocol("Duplicate internal MySQL bind index"));
        }
        Ok(if cfg!(feature = "mysql") {
            "?".to_owned()
        } else {
            format!("${}", assigned[i])
        })
    })?;
    let sql = match rendered {
        Cow::Owned(rendered) => Arc::new(rendered),
        Cow::Borrowed(_) => sql,
    };
    Ok(BuiltSql { sql, bind_values })
}
