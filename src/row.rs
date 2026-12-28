//! Rows. The driver returns a complete result, so a cursor owns its rows.

use std::ops::Range;
use std::sync::Arc;

use cubrid_client::QueryResult as DriverResult;
use cubrid_protocol::types::ColumnMetaData;
use cubrid_protocol::value::Value;
use diesel::QueryResult;
use diesel::row::{Field, IntoOwnedRow, PartialRow, Row, RowIndex, RowSealed};

use crate::{Cubrid, CubridValue};

/// Iterates over the rows of a query.
#[derive(Debug)]
pub struct CubridCursor {
    columns: Arc<[ColumnMetaData]>,
    rows: std::vec::IntoIter<Vec<Value>>,
}

impl CubridCursor {
    pub(crate) fn new(result: DriverResult) -> Self {
        Self { columns: result.columns.into(), rows: result.rows.into_iter() }
    }
}

impl Iterator for CubridCursor {
    type Item = QueryResult<CubridRow>;

    fn next(&mut self) -> Option<Self::Item> {
        let values = self.rows.next()?;
        Some(Ok(CubridRow { columns: Arc::clone(&self.columns), values }))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.rows.size_hint()
    }
}

/// One row of a result.
#[derive(Debug, Clone)]
pub struct CubridRow {
    columns: Arc<[ColumnMetaData]>,
    values: Vec<Value>,
}

impl RowSealed for CubridRow {}

impl RowIndex<usize> for CubridRow {
    fn idx(&self, idx: usize) -> Option<usize> {
        (idx < self.values.len()).then_some(idx)
    }
}

impl RowIndex<&str> for CubridRow {
    fn idx(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|column| column.name == name)
    }
}

impl<'a> Row<'a, Cubrid> for CubridRow {
    type Field<'f>
        = CubridField<'f>
    where
        'a: 'f,
        Self: 'f;
    type InnerPartialRow = Self;

    fn field_count(&self) -> usize {
        self.values.len()
    }

    fn get<'b, I>(&'b self, idx: I) -> Option<CubridField<'b>>
    where
        'a: 'b,
        Self: RowIndex<I>,
    {
        let idx = self.idx(idx)?;
        Some(CubridField { column: self.columns.get(idx)?, value: self.values.get(idx)? })
    }

    fn partial_row(&self, range: Range<usize>) -> PartialRow<'_, Self> {
        PartialRow::new(self, range)
    }
}

impl<'a> IntoOwnedRow<'a, Cubrid> for CubridRow {
    type OwnedRow = Self;
    type Cache = ();

    fn into_owned(self, (): &mut ()) -> Self {
        self
    }
}

/// One column of a row.
#[derive(Debug, Clone, Copy)]
pub struct CubridField<'a> {
    column: &'a ColumnMetaData,
    value: &'a Value,
}

impl<'a> Field<'a, Cubrid> for CubridField<'a> {
    fn field_name(&self) -> Option<&str> {
        Some(&self.column.name)
    }

    fn value(&self) -> Option<CubridValue<'_>> {
        (!self.value.is_null()).then(|| CubridValue::new(self.value, self.column.column_type))
    }
}
