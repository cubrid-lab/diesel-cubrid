//! Values on their way to and from the driver.

use cubrid_protocol::constants::DataType;
use cubrid_protocol::value::Value;
use diesel::QueryResult;
use diesel::query_builder::bind_collector::BindData;
use diesel::query_builder::{BindCollector, MoveableBindCollector};
use diesel::result::Error::SerializationError;
use diesel::serialize::{IsNull, Output, ToSql};
use diesel::sql_types::HasSqlType;

use crate::Cubrid;

/// The CUBRID column type that a Diesel SQL type is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CubridType {
    /// `SMALLINT`, also used for booleans.
    SmallInt,
    /// `INTEGER`
    Integer,
    /// `BIGINT`
    BigInt,
    /// `FLOAT`
    Float,
    /// `DOUBLE`
    Double,
    /// `VARCHAR`
    Varchar,
    /// `BIT VARYING`
    VarBit,
    /// `DATE`
    Date,
    /// `TIME`
    Time,
    /// `DATETIME`, which keeps milliseconds. `TIMESTAMP` does not.
    Datetime,
}

/// A value that the server returned.
#[derive(Debug, Clone, Copy)]
pub struct CubridValue<'a> {
    value: &'a Value,
    column_type: DataType,
}

impl<'a> CubridValue<'a> {
    pub(crate) fn new(value: &'a Value, column_type: DataType) -> Self {
        Self { value, column_type }
    }

    /// The value as the driver decoded it. Never [`Value::Null`].
    pub fn value(&self) -> &'a Value {
        self.value
    }

    /// The type that the server declared for the column. It is [`DataType::Null`] for an
    /// expression whose type depends on a bound value, such as `id + ?`.
    pub fn column_type(&self) -> DataType {
        self.column_type
    }

    /// The error for a value that does not fit the requested Rust type.
    pub(crate) fn mismatch<T>(
        &self,
        wanted: &str,
    ) -> Result<T, Box<dyn std::error::Error + Send + Sync>> {
        // The value itself may be private, so only its type is named.
        Err(match self.column_type {
            DataType::Null => format!("cannot read this expression with a bound value as {wanted}"),
            declared => format!("cannot read a CUBRID {declared:?} column as {wanted}"),
        }
        .into())
    }
}

/// A value to bind. Text and bytes stay borrowed until the statement runs.
#[derive(Debug, Clone, PartialEq)]
pub struct CubridBind<'a>(pub(crate) BindValue<'a>);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BindValue<'a> {
    Text(&'a str),
    Bytes(&'a [u8]),
    Other(Value),
}

impl CubridBind<'_> {
    fn to_value(&self) -> Value {
        match &self.0 {
            BindValue::Text(text) => Value::String((*text).to_owned()),
            BindValue::Bytes(bytes) => Value::Bytes(bytes.to_vec()),
            BindValue::Other(value) => value.clone(),
        }
    }
}

impl<'a> From<&'a str> for CubridBind<'a> {
    fn from(text: &'a str) -> Self {
        Self(BindValue::Text(text))
    }
}

impl<'a> From<&'a [u8]> for CubridBind<'a> {
    fn from(bytes: &'a [u8]) -> Self {
        Self(BindValue::Bytes(bytes))
    }
}

impl From<Value> for CubridBind<'_> {
    fn from(value: Value) -> Self {
        Self(BindValue::Other(value))
    }
}

/// Collects the bound values of a query in order.
#[derive(Debug, Default)]
pub struct CubridBindCollector<'a> {
    binds: Vec<(CubridType, CubridBind<'a>)>,
}

impl CubridBindCollector<'_> {
    pub(crate) fn into_values(self) -> Vec<Value> {
        self.binds.iter().map(|(_, bind)| bind.to_value()).collect()
    }
}

impl<'a> BindCollector<'a, Cubrid> for CubridBindCollector<'a> {
    type Buffer = CubridBind<'a>;

    fn push_bound_value<T, U>(&mut self, bind: &'a U, metadata_lookup: &mut ()) -> QueryResult<()>
    where
        Cubrid: HasSqlType<T>,
        U: ToSql<T, Cubrid> + ?Sized + 'a,
    {
        let metadata = <Cubrid as HasSqlType<T>>::metadata(metadata_lookup);
        let mut out = Output::new(CubridBind::from(Value::Null), metadata_lookup);
        let is_null = bind.to_sql(&mut out).map_err(SerializationError)?;
        let value = match is_null {
            IsNull::No => out.into_inner(),
            IsNull::Yes => CubridBind::from(Value::Null),
        };
        self.binds.push((metadata, value));
        Ok(())
    }

    fn push_null_value(&mut self, metadata: CubridType) -> QueryResult<()> {
        self.binds.push((metadata, CubridBind::from(Value::Null)));
        Ok(())
    }
}

/// Bound values that no longer borrow from the query.
#[derive(Debug)]
pub struct CubridBindData(Vec<(CubridType, Value)>);

impl BindData for CubridBindData {
    fn len(&self) -> usize {
        self.0.len()
    }
}

impl MoveableBindCollector<Cubrid> for CubridBindCollector<'_> {
    type BindData = CubridBindData;

    fn moveable(&self) -> CubridBindData {
        CubridBindData(self.binds.iter().map(|(ty, bind)| (*ty, bind.to_value())).collect())
    }

    fn append_bind_data(&mut self, from: &CubridBindData) {
        self.binds.extend(from.0.iter().map(|(ty, value)| (*ty, CubridBind::from(value.clone()))));
    }

    fn push_debug_binds<'a, 'b>(
        bind_data: &CubridBindData,
        f: &'a mut Vec<Box<dyn std::fmt::Debug + 'b>>,
    ) {
        f.extend(bind_data.0.iter().map(|(ty, _)| Box::new(*ty) as Box<dyn std::fmt::Debug>));
    }
}
