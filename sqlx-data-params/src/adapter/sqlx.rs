use crate::{FilterValue, Params, SqlxError};
use sqlx_data_integration::{
    Arguments, BoxDynError, DB, Database, DbArgumentBuffer, DbArguments, Encode, IntoArguments,
    IsNull, Result, Type, TypeInfo,
};

// Import all types from sqlx_data_integration
use sqlx_data_integration::{
    BString, BitVec, Date, DateTime, Decimal, IpNet, IpNetwork, MacAddress, NaiveDate,
    NaiveDateTime, NaiveTime, PrimitiveDateTime, Time, Uuid,
};

// Local type alias to resolve Json generic
#[cfg(feature = "json")]
type Json = sqlx_data_integration::Json<sqlx_data_integration::JsonValue>;
#[cfg(not(feature = "json"))]
type Json = String;

fn bind_filter_values(values: &[FilterValue]) -> Result<DbArguments<'static>> {
    let mut args = DbArguments::default();
    args.reserve(values.len(), 0);
    for value in values {
        args.add(value).map_err(SqlxError::Encode)?;
    }
    Ok(args)
}

impl IntoArguments<DB> for FilterValue {
    #[allow(clippy::expect_used)]
    fn into_arguments(self) -> DbArguments<'static> {
        bind_filter_values(std::slice::from_ref(&self))
            .expect("unsupported argument in filter value")
    }
}

impl FilterValue {
    pub fn build_arguments<'q, DB>(filters: &'q [FilterValue]) -> Result<DbArguments<'q>>
    where
        DB: Database,
        FilterValue: Encode<'q, DB> + Type<DB>,
    {
        bind_filter_values(filters)
    }
}

impl Params {
    /// Builds arguments from multiple FilterValues for SQLx queries.
    ///
    /// Example:
    /// ```rust
    /// use sqlx_data_params::{ParamsBuilder, FilterValue, IntoParams};
    /// let params = ParamsBuilder::default()
    ///     .filter()
    ///     .eq("id", 42)
    ///     .eq("name", "example")
    ///     .done()
    ///     .build();
    /// let filters = vec![FilterValue::Int(42), FilterValue::String("example".into())];
    /// let args = params.build_arguments(&filters);
    /// // sqlx::query_scalar_with::<_, i32, _>("SELECT * FROM users WHERE id = ? AND name = ?", args);
    /// ```
    pub fn build_arguments<'q>(
        &'q self,
        bind_values: &'q [FilterValue],
    ) -> impl Fn() -> Result<DbArguments<'q>> + 'q {
        move || bind_filter_values(bind_values)
    }
}

// Drivers read produces() before encoding the parameter. Both operations must use
// the same native type, including the integer representations selected per backend.
macro_rules! impl_filter_encoding {
    ($( $(#[$attr:meta])* $variant:pat => $native:expr ),+ $(,)?) => {
        impl Encode<'_, DB> for FilterValue {
            fn encode_by_ref(&self, buf: &mut DbArgumentBuffer<'_>) -> Result<IsNull, BoxDynError> {
                match self {
                    $( $(#[$attr])* $variant => Encode::<DB>::encode_by_ref($native, buf), )+
                    #[cfg(not(feature = "mysql"))]
                    FilterValue::UInt(value) => Encode::<DB>::encode_by_ref(&i64::try_from(*value)?, buf),
                    FilterValue::Array(_) => Err("Array binding not supported".into()),
                }
            }

            fn produces(&self) -> Option<TypeInfo> {
                fn native_type<'q, T: Encode<'q, DB> + Type<DB>>(value: &T) -> TypeInfo {
                    value.produces().unwrap_or_else(T::type_info)
                }
                match self {
                    $( $(#[$attr])* $variant => Some(native_type($native)), )+
                    #[cfg(not(feature = "mysql"))]
                    FilterValue::UInt(_) => Some(<i64 as Type<DB>>::type_info()),
                    FilterValue::Array(_) => None,
                }
            }
        }
    }
}

impl_filter_encoding! {
    FilterValue::String(s) => s,
    FilterValue::Int(i) => i,
    #[cfg(feature = "mysql")]
    FilterValue::UInt(u) => u,
    #[cfg(feature = "postgres")]
    FilterValue::Bool(b) => b,
    #[cfg(not(feature = "postgres"))]
    FilterValue::Bool(b) => &i64::from(*b),
    FilterValue::Float(f) => f,
    FilterValue::Blob(bytes) => bytes,
    FilterValue::Null => &None::<i32>,
    #[cfg(feature = "json")]
    FilterValue::Json(value) => value,
    #[cfg(feature = "uuid")]
    FilterValue::Uuid(value) => value,
    #[cfg(feature = "chrono")]
    FilterValue::DateTimeChrono(value) => value,
    #[cfg(all(feature = "time", not(feature = "chrono")))]
    FilterValue::OffsetDateTime(value) => value,
    #[cfg(all(feature = "time", not(feature = "chrono")))]
    FilterValue::PrimitiveDateTime(value) => value,
    #[cfg(all(feature = "time", not(feature = "chrono")))]
    FilterValue::Date(value) => value,
    #[cfg(all(feature = "time", not(feature = "chrono")))]
    FilterValue::Time(value) => value,
    #[cfg(all(feature = "jiff", not(feature = "chrono"), not(feature = "time")))]
    FilterValue::DateTimeJiff(value) => value,
    #[cfg(any(feature = "chrono", all(feature = "jiff", not(feature = "time"))))]
    FilterValue::NaiveDateTime(value) => value,
    #[cfg(any(feature = "chrono", all(feature = "jiff", not(feature = "time"))))]
    FilterValue::NaiveDate(value) => value,
    #[cfg(any(feature = "chrono", all(feature = "jiff", not(feature = "time"))))]
    FilterValue::NaiveTime(value) => value,
    #[cfg(any(feature = "rust_decimal", feature = "bigdecimal"))]
    FilterValue::Decimal(value) => value,
    #[cfg(feature = "ipnet")]
    FilterValue::IpNet(value) => value,
    #[cfg(all(feature = "ipnet", feature = "postgres"))]
    FilterValue::Ipv4Net(value) => &IpNet::from(*value),
    #[cfg(all(feature = "ipnet", feature = "postgres"))]
    FilterValue::Ipv6Net(value) => &IpNet::from(*value),
    #[cfg(all(feature = "ipnet", feature = "sqlite"))]
    FilterValue::Ipv4Net(value) | FilterValue::Ipv6Net(value) => value,
    #[cfg(feature = "ipnetwork")]
    FilterValue::IpNetwork(value) => value,
    #[cfg(feature = "mac_address")]
    FilterValue::MacAddress(value) => value,
    #[cfg(feature = "bit-vec")]
    FilterValue::BitVec(value) => value,
    #[cfg(feature = "bstr")]
    FilterValue::BStr(value) => value,
    #[cfg(feature = "regexp")]
    FilterValue::Regex(value) => value,
}

/// Enhanced Type implementation with comprehensive type support for FilterValue.
///
/// Provides SQL type compatibility for all supported FilterValue variants including
/// UUID, DateTime, Decimal, Network types, and more through feature flags.
impl Type<DB> for FilterValue
where
    String: Type<DB>,
    i64: Type<DB>,
    f64: Type<DB>,
    bool: Type<DB>,
    Vec<u8>: Type<DB>,
    Json: Type<DB>,
    Uuid: Type<DB>,
    DateTime: Type<DB>,
    NaiveDateTime: Type<DB>,
    NaiveDate: Type<DB>,
    NaiveTime: Type<DB>,
    PrimitiveDateTime: Type<DB>,
    Date: Type<DB>,
    Time: Type<DB>,
    Decimal: Type<DB>,
    IpNet: Type<DB>,
    IpNetwork: Type<DB>,
    BitVec: Type<DB>,
    BString: Type<DB>,
    MacAddress: Type<DB>,
{
    fn type_info() -> TypeInfo {
        <i64 as Type<DB>>::type_info()
    }

    fn compatible(ty: &TypeInfo) -> bool {
        <String as Type<DB>>::compatible(ty)
            || <i64 as Type<DB>>::compatible(ty)
            || <f64 as Type<DB>>::compatible(ty)
            || <bool as Type<DB>>::compatible(ty)
            || <Vec<u8> as Type<DB>>::compatible(ty)
            || <Json as Type<DB>>::compatible(ty)
            || <Uuid as Type<DB>>::compatible(ty)
            || <DateTime as Type<DB>>::compatible(ty)
            || <NaiveDateTime as Type<DB>>::compatible(ty)
            || <NaiveDate as Type<DB>>::compatible(ty)
            || <NaiveTime as Type<DB>>::compatible(ty)
            || <PrimitiveDateTime as Type<DB>>::compatible(ty)
            || <Date as Type<DB>>::compatible(ty)
            || <Time as Type<DB>>::compatible(ty)
            || <Decimal as Type<DB>>::compatible(ty)
            || <IpNet as Type<DB>>::compatible(ty)
            || <IpNetwork as Type<DB>>::compatible(ty)
            || <BitVec as Type<DB>>::compatible(ty)
            || <BString as Type<DB>>::compatible(ty)
            || <MacAddress as Type<DB>>::compatible(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_report_the_native_driver_type() {
        fn assert_native<'q, T: Encode<'q, DB> + Type<DB>>(filter: FilterValue, native: T) {
            let expected = native.produces().unwrap_or_else(T::type_info);
            assert_eq!(filter.produces(), Some(expected));
            let mut args = DbArguments::default();
            args.add(filter).unwrap();
        }

        assert_native(FilterValue::String("Ada".into()), "Ada".to_owned());
        assert_native(FilterValue::Blob(vec![1, 2]), vec![1u8, 2]);
        assert_native(FilterValue::Null, None::<i32>);
        #[cfg(feature = "postgres")]
        assert_native(FilterValue::Bool(true), true);
        #[cfg(not(feature = "postgres"))]
        assert_native(FilterValue::Bool(true), 1i64);
        #[cfg(feature = "mysql")]
        assert_native(FilterValue::UInt(u64::MAX), u64::MAX);
        #[cfg(not(feature = "mysql"))]
        assert_native(FilterValue::UInt(42), 42i64);
        #[cfg(feature = "json")]
        assert_native(
            FilterValue::Json(42.into()),
            sqlx_data_integration::JsonValue::from(42),
        );
        #[cfg(feature = "uuid")]
        assert_native(FilterValue::Uuid(Uuid::nil()), Uuid::nil());
        #[cfg(feature = "chrono")]
        {
            let date = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
            assert_native(FilterValue::NaiveDate(date), date);
        }
    }

    #[test]
    #[cfg(not(feature = "mysql"))]
    fn unsigned_arguments_must_fit_the_driver_integer() {
        let bind = |value| bind_filter_values(&[FilterValue::UInt(value)]);
        assert!(bind(i64::MAX as u64).is_ok());
        assert!(matches!(
            bind(i64::MAX as u64 + 1),
            Err(SqlxError::Encode(_))
        ));
    }

    #[test]
    fn arguments_own_temporary_values_and_reject_unexpanded_arrays() {
        let args = {
            let values = [
                FilterValue::from(String::from("temporary")),
                FilterValue::Null,
            ];
            FilterValue::build_arguments::<DB>(&values).unwrap()
        };
        assert_eq!(args.len(), 2);

        let array = FilterValue::Array(vec![FilterValue::Int(1)]);
        assert!(matches!(
            FilterValue::build_arguments::<DB>(&[array]),
            Err(SqlxError::Encode(_))
        ));
    }
}
