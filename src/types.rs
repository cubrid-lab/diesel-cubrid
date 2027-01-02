//! Conversions between Rust types and driver values.
//!
//! Reading widens integers and floats where no digit can be lost, because CUBRID types
//! some expressions narrower than Diesel does: `SUM` of an `INTEGER` column is an
//! `INTEGER`, while Diesel declares `BigInt`. Everything else that does not match is an error.

use cubrid_protocol::value::Value;
use diesel::deserialize::{self, FromSql, FromSqlRef};
use diesel::serialize::{self, IsNull, Output, ToSql};
use diesel::sql_types::{BigInt, Binary, Bool, Double, Float, Integer, SmallInt, Text};

use crate::{Cubrid, CubridValue};

macro_rules! to_sql {
    ($($sql:ty, $rust:ty => $variant:ident);+ $(;)?) => {$(
        impl ToSql<$sql, Cubrid> for $rust {
            fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Cubrid>) -> serialize::Result {
                out.set_value(Value::$variant((*self).into()));
                Ok(IsNull::No)
            }
        }
    )+};
}

to_sql! {
    // CUBRID has no boolean column type; `SMALLINT` holds 0 or 1.
    Bool, bool => Short;
    SmallInt, i16 => Short;
    Integer, i32 => Int;
    BigInt, i64 => Long;
    Float, f32 => Float;
    Double, f64 => Double;
}

impl ToSql<Text, Cubrid> for str {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Cubrid>) -> serialize::Result {
        out.set_value(self);
        Ok(IsNull::No)
    }
}

impl ToSql<Binary, Cubrid> for [u8] {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Cubrid>) -> serialize::Result {
        if self.is_empty() {
            // The server would store NULL in place of the empty value.
            return Err("CUBRID cannot bind an empty byte string; it would become NULL".into());
        }
        out.set_value(self);
        Ok(IsNull::No)
    }
}

impl FromSql<Bool, Cubrid> for bool {
    fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
        match value.value().as_i64() {
            Some(0) => Ok(false),
            Some(1) => Ok(true),
            Some(_) => Err("a boolean column holds an integer other than 0 or 1".into()),
            None => value.mismatch("bool"),
        }
    }
}

impl FromSql<SmallInt, Cubrid> for i16 {
    fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
        match value.value() {
            Value::Short(v) => Ok(*v),
            _ => value.mismatch("i16"),
        }
    }
}

impl FromSql<Integer, Cubrid> for i32 {
    fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
        match value.value() {
            Value::Short(v) => Ok((*v).into()),
            Value::Int(v) => Ok(*v),
            _ => value.mismatch("i32"),
        }
    }
}

impl FromSql<BigInt, Cubrid> for i64 {
    fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
        match value.value() {
            Value::Short(v) => Ok((*v).into()),
            Value::Int(v) => Ok((*v).into()),
            Value::Long(v) => Ok(*v),
            _ => value.mismatch("i64"),
        }
    }
}

impl FromSql<Float, Cubrid> for f32 {
    fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
        match value.value() {
            Value::Float(v) => Ok(*v),
            _ => value.mismatch("f32"),
        }
    }
}

impl FromSql<Double, Cubrid> for f64 {
    fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
        match value.value() {
            Value::Float(v) => Ok((*v).into()),
            Value::Double(v) => Ok(*v),
            _ => value.mismatch("f64"),
        }
    }
}

impl<'a> FromSqlRef<'a, Text, Cubrid> for &'a str {
    fn from_sql(value: &'a mut CubridValue<'_>) -> deserialize::Result<Self> {
        match value.value() {
            // The driver also carries NUMERIC and ENUM as text; only character columns count.
            Value::String(v) if may_be_character(value) => Ok(v),
            _ => value.mismatch("text"),
        }
    }
}

/// An expression with a bound value, such as `COALESCE(name, ?)`, has the column type `Null`.
/// The driver does not say which type the server sent with the value, so a `NUMERIC` result
/// of such an expression cannot be told from text.
fn may_be_character(value: &CubridValue<'_>) -> bool {
    use cubrid_protocol::constants::DataType::{Char, NChar, Null, String, VarNChar};
    matches!(value.column_type(), Char | String | NChar | VarNChar | Null)
}

impl<'a> FromSqlRef<'a, Binary, Cubrid> for &'a [u8] {
    fn from_sql(value: &'a mut CubridValue<'_>) -> deserialize::Result<Self> {
        match value.value() {
            Value::Bytes(v) => Ok(v),
            _ => value.mismatch("bytes"),
        }
    }
}

#[cfg(feature = "chrono")]
mod chrono_types {
    use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
    use diesel::sql_types::{Date, Time, Timestamp};

    use super::*;

    type BoxError = Box<dyn std::error::Error + Send + Sync>;

    // CUBRID accepts years 1 to 9999.
    fn year(date: NaiveDate) -> Result<i16, BoxError> {
        match i16::try_from(date.year()) {
            Ok(year @ 1..=9999) => Ok(year),
            _ => Err(format!("CUBRID cannot store the year {}", date.year()).into()),
        }
    }

    /// Calendar fields are below 60, so the conversion cannot fail.
    fn small(field: u32) -> i16 {
        field as i16
    }

    fn date(year: i16, month: i16, day: i16) -> Result<NaiveDate, BoxError> {
        // CUBRID also stores the zero date, which chrono cannot represent.
        u32::try_from(month)
            .ok()
            .zip(u32::try_from(day).ok())
            .and_then(|(month, day)| NaiveDate::from_ymd_opt(year.into(), month, day))
            .ok_or_else(|| "the column holds a date that chrono cannot represent".into())
    }

    fn time(hour: i16, minute: i16, second: i16, ms: i16) -> Result<NaiveTime, BoxError> {
        let field = |value: i16| u32::try_from(value).ok();
        field(hour)
            .zip(field(minute))
            .zip(field(second))
            .zip(field(ms))
            .and_then(|(((h, m), s), ms)| NaiveTime::from_hms_milli_opt(h, m, s, ms))
            .ok_or_else(|| "the column holds a time that chrono cannot represent".into())
    }

    impl ToSql<Date, Cubrid> for NaiveDate {
        fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Cubrid>) -> serialize::Result {
            out.set_value(Value::Date {
                year: year(*self)?,
                month: small(self.month()),
                day: small(self.day()),
            });
            Ok(IsNull::No)
        }
    }

    impl FromSql<Date, Cubrid> for NaiveDate {
        fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
            match *value.value() {
                Value::Date { year, month, day } => date(year, month, day),
                _ => value.mismatch("NaiveDate"),
            }
        }
    }

    impl ToSql<Time, Cubrid> for NaiveTime {
        fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Cubrid>) -> serialize::Result {
            if self.nanosecond() != 0 {
                return Err("a CUBRID TIME column stores whole seconds only".into());
            }
            out.set_value(Value::Time {
                hour: small(self.hour()),
                minute: small(self.minute()),
                second: small(self.second()),
            });
            Ok(IsNull::No)
        }
    }

    impl FromSql<Time, Cubrid> for NaiveTime {
        fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
            match *value.value() {
                Value::Time { hour, minute, second } => time(hour, minute, second, 0),
                _ => value.mismatch("NaiveTime"),
            }
        }
    }

    impl ToSql<Timestamp, Cubrid> for NaiveDateTime {
        /// Binds a `DATETIME`. Digits below a millisecond are cut, because CUBRID has no
        /// type that stores them and a clock reading almost always carries them.
        fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Cubrid>) -> serialize::Result {
            let ms = self.nanosecond() / 1_000_000;
            if ms > 999 {
                return Err("CUBRID cannot store a leap second".into());
            }
            out.set_value(Value::Datetime {
                year: year(self.date())?,
                month: small(self.month()),
                day: small(self.day()),
                hour: small(self.hour()),
                minute: small(self.minute()),
                second: small(self.second()),
                ms: small(ms),
            });
            Ok(IsNull::No)
        }
    }

    impl FromSql<Timestamp, Cubrid> for NaiveDateTime {
        /// Reads `DATETIME` and `TIMESTAMP` columns, not their time zone variants.
        fn from_sql(value: CubridValue<'_>) -> deserialize::Result<Self> {
            match *value.value() {
                Value::Datetime { year, month, day, hour, minute, second, ms } => {
                    Ok(date(year, month, day)?.and_time(time(hour, minute, second, ms)?))
                }
                Value::Timestamp { year, month, day, hour, minute, second } => {
                    Ok(date(year, month, day)?.and_time(time(hour, minute, second, 0)?))
                }
                _ => value.mismatch("NaiveDateTime"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use cubrid_protocol::constants::DataType;

    use super::*;

    fn read<T, ST>(value: &Value, column_type: DataType) -> deserialize::Result<T>
    where
        T: FromSql<ST, Cubrid>,
    {
        T::from_sql(CubridValue::new(value, column_type))
    }

    // Reading widens a narrower server value losslessly: a SMALLINT can be
    // read as i32 or i64, an INTEGER as i64, and a FLOAT as f64. This is
    // what lets an expression the server types narrowly (for example SUM
    // over an INTEGER column) fill the wider type Diesel declares.
    #[test]
    fn numeric_values_widen_without_a_database() {
        assert_eq!(read::<i32, Integer>(&Value::Short(-7), DataType::Short).unwrap(), -7);
        assert_eq!(
            read::<i64, BigInt>(&Value::Short(i16::MAX), DataType::Short).unwrap(),
            i64::from(i16::MAX)
        );
        assert_eq!(
            read::<i64, BigInt>(&Value::Int(i32::MIN), DataType::Int).unwrap(),
            i64::from(i32::MIN)
        );
        assert_eq!(read::<f64, Double>(&Value::Float(1.5), DataType::Float).unwrap(), 1.5);
        // Exact-width reads keep working alongside the widening ones.
        assert_eq!(read::<i16, SmallInt>(&Value::Short(3), DataType::Short).unwrap(), 3);
        assert_eq!(read::<f32, Float>(&Value::Float(-0.25), DataType::Float).unwrap(), -0.25);
    }

    // The reverse direction is rejected by variant, even when the particular
    // value would fit, so a wider column is never silently truncated. The
    // error names the column and wanted types only, never the value, which
    // may be private.
    #[test]
    fn numeric_values_do_not_narrow_and_errors_hide_the_value() {
        let messages = [
            read::<i16, SmallInt>(&Value::Int(424_242), DataType::Int).unwrap_err().to_string(),
            read::<i32, Integer>(&Value::Long(424_242), DataType::Bigint).unwrap_err().to_string(),
            read::<f32, Float>(&Value::Double(424_242.5), DataType::Double)
                .unwrap_err()
                .to_string(),
        ];
        for message in messages {
            assert!(!message.contains("424242"), "error leaked the value: {message}");
            assert!(message.contains("cannot read"), "{message}");
        }
    }
}
