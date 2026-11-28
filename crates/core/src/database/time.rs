use sqlx::{
    Decode, Postgres, Type,
    postgres::{PgTypeInfo, PgValueRef},
};

/// Decodes a nullable `timestamptz` column into `Option<jiff::Timestamp>`.
///
/// sqlx's `#[sqlx(try_from = ..)]` cannot target `Option<jiff_sqlx::Timestamp>` directly: the
/// required `TryFrom<Option<jiff_sqlx::Timestamp>> for Option<jiff::Timestamp>` would be an impl
/// between foreign types. Use as `#[sqlx(try_from = "OptionalTimestamp")]`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OptionalTimestamp(Option<jiff_sqlx::Timestamp>);

impl Type<Postgres> for OptionalTimestamp {
    fn type_info() -> PgTypeInfo {
        <jiff_sqlx::Timestamp as Type<Postgres>>::type_info()
    }
    fn compatible(ty: &PgTypeInfo) -> bool {
        <jiff_sqlx::Timestamp as Type<Postgres>>::compatible(ty)
    }
}

impl<'r> Decode<'r, Postgres> for OptionalTimestamp {
    fn decode(value: PgValueRef<'r>) -> Result<Self, sqlx::error::BoxDynError> {
        <Option<jiff_sqlx::Timestamp> as Decode<'r, Postgres>>::decode(value).map(Self)
    }
}

impl From<OptionalTimestamp> for Option<jiff::Timestamp> {
    fn from(value: OptionalTimestamp) -> Self {
        value.0.map(jiff_sqlx::Timestamp::to_jiff)
    }
}
