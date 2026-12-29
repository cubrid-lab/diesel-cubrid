//! The backend type and its dialect. `docs/DIALECT_EVIDENCE.md` holds the statement that
//! justifies each choice.

use diesel::backend::sql_dialect::{
    aggregate_function_expressions, alias_syntax, array_comparison, batch_insert_support,
    batch_update_support, built_in_window_function_require_order, default_keyword_for_insert,
    default_value_clause, from_clause_syntax, on_conflict_clause, returning_clause,
    select_statement_syntax, sql_function_parameter_notation, window_frame_clause_group_support,
    window_frame_exclusion_support,
};
use diesel::backend::{Backend, DieselReserveSpecialization, SqlDialect, TrustedBackend};
use diesel::sql_types::{self, HasSqlType, TypeMetadata};

use crate::query_builder::{CubridConcatClause, CubridExistsSyntax, CubridQueryBuilder};
use crate::value::{CubridBindCollector, CubridType, CubridValue};

/// The CUBRID backend.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cubrid;

impl Backend for Cubrid {
    type QueryBuilder = CubridQueryBuilder;
    type RawValue<'a> = CubridValue<'a>;
    type BindCollector<'a> = CubridBindCollector<'a>;
}

impl TypeMetadata for Cubrid {
    type TypeMetadata = CubridType;
    type MetadataLookup = ();
}

impl SqlDialect for Cubrid {
    type ReturningClause = returning_clause::DoesNotSupportReturningClause;
    type OnConflictClause = on_conflict_clause::DoesNotSupportOnConflictClause;
    type InsertWithDefaultKeyword = default_keyword_for_insert::IsoSqlDefaultKeyword;
    type BatchInsertSupport = batch_insert_support::PostgresLikeBatchInsertSupport;
    type BatchUpdateSupport = batch_update_support::DoesNotSupportBatchUpdate;
    // `||` is an operator only while the server parameter `pipes_as_concat` is on.
    type ConcatClause = CubridConcatClause;
    type DefaultValueClauseForInsert = default_value_clause::AnsiDefaultValueClause;
    type EmptyFromClauseSyntax = from_clause_syntax::AnsiSqlFromClauseSyntax;
    // A select list accepts `(EXISTS (...))` but not `EXISTS (...)`.
    type ExistsSyntax = CubridExistsSyntax;
    type ArrayComparison = array_comparison::AnsiSqlArrayComparison;
    type SelectStatementSyntax = select_statement_syntax::AnsiSqlSelectStatement;
    type AliasSyntax = alias_syntax::AsAliasSyntax;
    type WindowFrameClauseGroupSupport = window_frame_clause_group_support::NoGroupWindowFrameUnit;
    type WindowFrameExclusionSupport = window_frame_exclusion_support::NoFrameFrameExclusionSupport;
    type AggregateFunctionExpressions =
        aggregate_function_expressions::NoAggregateFunctionExpressions;
    type BuiltInWindowFunctionRequireOrder =
        built_in_window_function_require_order::NoOrderRequired;
    type SqlFunctionParameterNotation = sql_function_parameter_notation::PositionalNotationOnly;
}

impl DieselReserveSpecialization for Cubrid {}
impl TrustedBackend for Cubrid {}

macro_rules! sql_type {
    ($($diesel:ident => $cubrid:ident),+ $(,)?) => {$(
        impl HasSqlType<sql_types::$diesel> for Cubrid {
            fn metadata(_: &mut ()) -> CubridType {
                CubridType::$cubrid
            }
        }
    )+};
}

sql_type! {
    Bool => SmallInt,
    SmallInt => SmallInt,
    Integer => Integer,
    BigInt => BigInt,
    Float => Float,
    Double => Double,
    Text => Varchar,
    Binary => VarBit,
    Date => Date,
    Time => Time,
    Timestamp => Datetime,
}
