//! Rendering of Diesel queries as CUBRID SQL.

use std::sync::Arc;

use diesel::QueryResult;
use diesel::expression::Concat;
use diesel::expression::exists::Exists;
use diesel::query_builder::{
    All, AstPass, BoxedCloneLimitOffsetClause, BoxedLimitOffsetClause, Distinct, Except, Intersect,
    IntoBoxedClause, IntoBoxedCloneClause, LimitClause, LimitOffsetClause, NoLimitClause,
    NoOffsetClause, OffsetClause, ParenthesisWrapper, QueryBuilder, QueryFragment,
    SupportsCombinationClause, Union,
};

use crate::Cubrid;

/// Builds the SQL text of a query, with `?` for every bound value.
#[derive(Debug, Default)]
pub struct CubridQueryBuilder {
    sql: String,
}

impl QueryBuilder<Cubrid> for CubridQueryBuilder {
    fn push_sql(&mut self, sql: &str) {
        self.sql.push_str(sql);
    }

    // Backticks quote an identifier in every server mode. Double quotes delimit a string
    // when the server parameter `ansi_quotes` is off.
    fn push_identifier(&mut self, identifier: &str) -> QueryResult<()> {
        self.sql.push('`');
        self.sql.push_str(&identifier.replace('`', "``"));
        self.sql.push('`');
        Ok(())
    }

    fn push_bind_param(&mut self) {
        self.sql.push('?');
    }

    fn finish(self) -> String {
        self.sql
    }
}

/// `CONCAT(left, right)`.
#[derive(Debug, Clone, Copy)]
pub struct CubridConcatClause;

impl<L, R> QueryFragment<Cubrid, CubridConcatClause> for Concat<L, R>
where
    L: QueryFragment<Cubrid>,
    R: QueryFragment<Cubrid>,
{
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        out.push_sql("CONCAT(");
        self.left.walk_ast(out.reborrow())?;
        out.push_sql(", ");
        self.right.walk_ast(out.reborrow())?;
        out.push_sql(")");
        Ok(())
    }
}

/// `(EXISTS (subselect))`.
#[derive(Debug, Clone, Copy)]
pub struct CubridExistsSyntax;

impl<T> QueryFragment<Cubrid, CubridExistsSyntax> for Exists<T>
where
    T: QueryFragment<Cubrid>,
{
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        out.push_sql("(EXISTS (");
        self.subselect.walk_ast(out.reborrow())?;
        out.push_sql("))");
        Ok(())
    }
}

impl SupportsCombinationClause<Union, Distinct> for Cubrid {}
impl SupportsCombinationClause<Union, All> for Cubrid {}
impl SupportsCombinationClause<Except, Distinct> for Cubrid {}
impl SupportsCombinationClause<Except, All> for Cubrid {}
impl SupportsCombinationClause<Intersect, Distinct> for Cubrid {}
impl SupportsCombinationClause<Intersect, All> for Cubrid {}

impl<T: QueryFragment<Cubrid>> QueryFragment<Cubrid> for ParenthesisWrapper<T> {
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        out.push_sql("(");
        self.inner.walk_ast(out.reborrow())?;
        out.push_sql(")");
        Ok(())
    }
}

/// CUBRID accepts `OFFSET` only after `LIMIT`, so an offset alone gets a limit that no table
/// reaches. The server adds the offset to the limit and rejects a sum above 2^63 - 1, so this
/// is 2^62.
const NO_LIMIT: &str = " LIMIT 4611686018427387904";

impl QueryFragment<Cubrid> for LimitOffsetClause<NoLimitClause, NoOffsetClause> {
    fn walk_ast<'b>(&'b self, _: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        Ok(())
    }
}

impl<L> QueryFragment<Cubrid> for LimitOffsetClause<LimitClause<L>, NoOffsetClause>
where
    LimitClause<L>: QueryFragment<Cubrid>,
{
    fn walk_ast<'b>(&'b self, out: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        self.limit_clause.walk_ast(out)
    }
}

impl<O> QueryFragment<Cubrid> for LimitOffsetClause<NoLimitClause, OffsetClause<O>>
where
    OffsetClause<O>: QueryFragment<Cubrid>,
{
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        out.push_sql(NO_LIMIT);
        self.offset_clause.walk_ast(out)
    }
}

impl<L, O> QueryFragment<Cubrid> for LimitOffsetClause<LimitClause<L>, OffsetClause<O>>
where
    LimitClause<L>: QueryFragment<Cubrid>,
    OffsetClause<O>: QueryFragment<Cubrid>,
{
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        self.limit_clause.walk_ast(out.reborrow())?;
        self.offset_clause.walk_ast(out)
    }
}

fn walk_boxed<'b, T>(
    limit: Option<&'b T>,
    offset: Option<&'b T>,
    mut out: AstPass<'_, 'b, Cubrid>,
) -> QueryResult<()>
where
    T: QueryFragment<Cubrid> + ?Sized,
{
    if let Some(limit) = limit {
        limit.walk_ast(out.reborrow())?;
    } else if offset.is_some() {
        out.push_sql(NO_LIMIT);
    }
    if let Some(offset) = offset {
        offset.walk_ast(out)?;
    }
    Ok(())
}

impl QueryFragment<Cubrid> for BoxedLimitOffsetClause<'_, Cubrid> {
    fn walk_ast<'b>(&'b self, out: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        walk_boxed(self.limit.as_ref(), self.offset.as_ref(), out)
    }
}

impl QueryFragment<Cubrid> for BoxedCloneLimitOffsetClause<'_, Cubrid> {
    fn walk_ast<'b>(&'b self, out: AstPass<'_, 'b, Cubrid>) -> QueryResult<()> {
        walk_boxed(self.limit.as_ref(), self.offset.as_ref(), out)
    }
}

// A boxed clause must know which part is missing, so each combination converts itself.
macro_rules! boxed_limit_offset {
    ($(($($generic:ident),*) $limit:ty, $offset:ty => $has_limit:tt $has_offset:tt;)+) => {$(
        impl<'a, $($generic),*> IntoBoxedClause<'a, Cubrid> for LimitOffsetClause<$limit, $offset>
        where
            $limit: QueryFragment<Cubrid> + Send + 'a,
            $offset: QueryFragment<Cubrid> + Send + 'a,
        {
            type BoxedClause = BoxedLimitOffsetClause<'a, Cubrid>;

            fn into_boxed(self) -> Self::BoxedClause {
                BoxedLimitOffsetClause {
                    limit: boxed_limit_offset!(@$has_limit Box::new(self.limit_clause)),
                    offset: boxed_limit_offset!(@$has_offset Box::new(self.offset_clause)),
                }
            }
        }

        impl<'a, $($generic),*> IntoBoxedCloneClause<'a, Cubrid>
            for LimitOffsetClause<$limit, $offset>
        where
            $limit: QueryFragment<Cubrid> + Send + Sync + 'a,
            $offset: QueryFragment<Cubrid> + Send + Sync + 'a,
        {
            type BoxedCloneClause = BoxedCloneLimitOffsetClause<'a, Cubrid>;

            fn into_boxed_clone(self) -> Self::BoxedCloneClause {
                BoxedCloneLimitOffsetClause {
                    limit: boxed_limit_offset!(@$has_limit Arc::new(self.limit_clause)),
                    offset: boxed_limit_offset!(@$has_offset Arc::new(self.offset_clause)),
                }
            }
        }
    )+};
    (@yes $value:expr) => { Some($value) };
    (@no $value:expr) => { None };
}

boxed_limit_offset! {
    () NoLimitClause, NoOffsetClause => no no;
    (L) LimitClause<L>, NoOffsetClause => yes no;
    (O) NoLimitClause, OffsetClause<O> => no yes;
    (L, O) LimitClause<L>, OffsetClause<O> => yes yes;
}

#[cfg(test)]
mod tests {
    use diesel::debug_query;
    use diesel::dsl::{exists, not};
    use diesel::prelude::*;

    use crate::Cubrid;

    diesel::table! {
        posts (id) {
            id -> Integer,
            #[sql_name = "select"]
            keyword -> Nullable<Text>,
            #[sql_name = "back`tick"]
            tick -> Text,
        }
    }

    macro_rules! sql {
        ($query:expr) => {{
            let text = debug_query::<Cubrid, _>(&$query).to_string();
            text.split(" -- binds").next().unwrap().to_owned()
        }};
    }

    #[test]
    fn identifiers_use_backticks_and_double_an_embedded_one() {
        assert_eq!(
            sql!(posts::table.select((posts::keyword, posts::tick))),
            "SELECT `posts`.`select`, `posts`.`back``tick` FROM `posts`"
        );
    }

    #[test]
    fn an_offset_alone_gets_a_limit_too() {
        let ids = || posts::table.select(posts::id);
        let start = "SELECT `posts`.`id` FROM `posts`";
        let all = " LIMIT 4611686018427387904 OFFSET ?";
        assert_eq!(sql!(ids()), start);
        assert_eq!(sql!(ids().limit(1)), format!("{start} LIMIT ?"));
        assert_eq!(sql!(ids().offset(1)), format!("{start}{all}"));
        assert_eq!(sql!(ids().limit(1).offset(1)), format!("{start} LIMIT ? OFFSET ?"));
    }

    #[test]
    fn a_boxed_query_renders_limit_and_offset_like_a_plain_one() {
        let ids = || posts::table.select(posts::id);
        assert_eq!(sql!(ids().into_boxed::<Cubrid>()), sql!(ids()));
        assert_eq!(sql!(ids().limit(1).into_boxed::<Cubrid>()), sql!(ids().limit(1)));
        assert_eq!(sql!(ids().offset(1).into_boxed::<Cubrid>()), sql!(ids().offset(1)));
        assert_eq!(sql!(ids().into_boxed::<Cubrid>().offset(1)), sql!(ids().offset(1)));
        assert_eq!(
            sql!(ids().into_boxed::<Cubrid>().limit(1).offset(1)),
            sql!(ids().limit(1).offset(1))
        );
    }

    #[test]
    fn exists_is_parenthesized() {
        assert_eq!(
            sql!(diesel::select(exists(posts::table.select(posts::id)))),
            "SELECT (EXISTS (SELECT `posts`.`id` FROM `posts`))"
        );
        assert_eq!(
            sql!(
                posts::table.select(posts::id).filter(not(exists(posts::table.select(posts::id))))
            ),
            "SELECT `posts`.`id` FROM `posts` WHERE  NOT ((EXISTS (SELECT `posts`.`id` FROM `posts`)))"
        );
    }

    #[test]
    fn concat_uses_the_function() {
        assert_eq!(
            sql!(posts::table.select(posts::tick.concat("x"))),
            "SELECT (CONCAT(`posts`.`back``tick`, ?)) FROM `posts`"
        );
    }

    #[test]
    fn a_batch_insert_uses_the_default_keyword() {
        assert_eq!(
            sql!(diesel::insert_into(posts::table).values(vec![
                (posts::id.eq(1), Some(posts::tick.eq("a"))),
                (posts::id.eq(2), None),
            ])),
            "INSERT INTO `posts` (`id`, `back``tick`) VALUES (?, ?), (?, DEFAULT)"
        );
    }
}
