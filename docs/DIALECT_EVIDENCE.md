# SQL dialect evidence

Which statements CUBRID accepts, and what this crate chooses because of it. Recorded 2026-12-28 with [`probes/dialect`](../probes/dialect), which runs every case of `cases.txt` twice: through `cubrid-client` (cubrid-rs revision `0e490ac`) and through the server's own `csql`. "Agree" means the same rows, or the same error text apart from the error number, which only the driver reports. Numbers must have the same digits, except `FLOAT` and `DOUBLE`, which `csql` rounds.

| Server | Cases | Driver and `csql` disagree | Tables left behind |
|---|---|---|---|
| 11.4.7.1995 | 107 | 0 | 0 |
| 11.2.9.0866 | 107 | 0 | 0 |
| 11.0.17.0452 | 107 | 0 | 0 |
| 10.2.19.9052 | 107 | 0 | 0 |

All servers were `cubrid/cubrid` containers with default parameters on Linux x86-64.

## Choices

Each row is one associated type of Diesel's `SqlDialect`. The last column names cases of the matrix below.

| Associated type | Choice | Cases |
|---|---|---|
| `ReturningClause` | `DoesNotSupportReturningClause` | `returning-*` |
| `OnConflictClause` | `DoesNotSupportOnConflictClause`. `ON DUPLICATE KEY UPDATE` and `REPLACE` exist, but react to every unique key instead of a named one. See [UPSERT.md](UPSERT.md). | `on-conflict*`, `on-duplicate-key*`, `insert-ignore`, `replace-into` |
| `InsertWithDefaultKeyword` | `IsoSqlDefaultKeyword` | `default-keyword*` |
| `BatchInsertSupport` | `PostgresLikeBatchInsertSupport`, Diesel's name for `VALUES (..), (DEFAULT, ..)` | `multi-row-insert` |
| `BatchUpdateSupport` | `DoesNotSupportBatchUpdate`. `UPDATE .. JOIN` works but is not a form Diesel generates. | `update-from`, `update-join` |
| `ConcatClause` | Own type that renders `CONCAT(a, b)` | `concat-*` and [server parameters](#server-parameters) |
| `DefaultValueClauseForInsert` | `AnsiDefaultValueClause` | `insert-default-values` |
| `EmptyFromClauseSyntax` | `AnsiSqlFromClauseSyntax` | `select-without-from`, `where-without-from` |
| `ExistsSyntax` | Own type that renders `(EXISTS (..))`, the one form that works both in a filter and in a select list | `exists-*` |
| `ArrayComparison` | `AnsiSqlArrayComparison`. Diesel renders an empty list as `1=0`, which avoids the rejected `IN ()`. | `in-*` |
| `SelectStatementSyntax` | `AnsiSqlSelectStatement`, with own fragments for `LIMIT` and `OFFSET` | `limit-*`, `offset-only` |
| `AliasSyntax` | `AsAliasSyntax` | `alias-*` |
| `WindowFrameClauseGroupSupport` | `NoGroupWindowFrameUnit`. See [gaps](#gaps): CUBRID rejects every frame clause. | `window-frame-*` |
| `WindowFrameExclusionSupport` | `NoFrameFrameExclusionSupport` | `window-frame-exclude` |
| `AggregateFunctionExpressions` | `NoAggregateFunctionExpressions` | `aggregate-filter`, `aggregate-order` |
| `BuiltInWindowFunctionRequireOrder` | `NoOrderRequired` | `window-*` |
| `SqlFunctionParameterNotation` | `PositionalNotationOnly` | `named-parameter` |

`UNION`, `EXCEPT` and `INTERSECT`, each with and without `ALL`, are switched on. Both sides are put in parentheses (`union-parenthesized`, `except`, `intersect`).

Identifiers are written in backticks, and a backtick inside a name is doubled. Placeholders are `?`.

`OFFSET` alone is rejected, so the query builder adds `LIMIT 4611686018427387904` (2^62). The server adds offset and limit. With the largest `BIGINT` as the limit, an ordered query that binds its offset fails with `-458 Overflow occurred in addition context` (`limit-max-bigint-bound-offset`). In such a query the sum of both must not go past the largest `BIGINT`, 2^63 - 1. With 2^62 as the limit, offsets up to 2^62 - 1 work (`limit-half-bigint-bound-offset`, `limit-half-bigint-largest-offset`). An offset of 2^62 fails with the same error instead of returning no rows (`limit-half-bigint-offset-too-large`).

## Server parameters

Three parameters change how SQL is read. The probe runs with the defaults and has no case for them. They were checked on 11.4.7 and 10.2.19 with `csql`, which takes a parameter from its environment, so the server's configuration stays as it is:

```bash
docker exec -i CONTAINER env CUBRID_ANSI_QUOTES=no CUBRID_PIPES_AS_CONCAT=no CUBRID_NO_BACKSLASH_ESCAPES=no \
    bash -lc 'exec csql -u dba testdb' <<'SQL'
SELECT "name";
SELECT 'x' || 'y';
SELECT CONCAT('x', 'y') AS `a`;
SELECT CHAR_LENGTH('a\nb');
SQL
```

With `ansi_quotes=no`, `pipes_as_concat=no` and `no_backslash_escapes=no`, `"name"` is a string and `'x' || 'y'` is a syntax error, while backticks and `CONCAT` keep working. `'a\nb'` then has three characters instead of four. Values are bound and never part of the statement text, so `no_backslash_escapes` does not affect them.

## Differences between versions

Results are the same on all four versions, except:

| Case | 11.4.7, 11.2.9 | 11.0.17, 10.2.19 |
|---|---|---|
| `quote-dot-in-one-identifier` | `` `dba.t` `` finds table `t` of `dba` | rejected; write `` `dba`.`t` `` |
| `where-integer`, `where-smallint-column`, `where-bound-value` | a number as a condition is rejected | accepted |
| `count-star-type` | `COUNT(*)` is a `BIGINT` | an `INTEGER` |

Error texts differ slightly between versions. The numbers do not.

## Gaps

Diesel gives a third-party backend no way to switch these off at compile time. They compile, and the server answers with a syntax error (`-493`):

- a window frame, such as `frame_by(frame::Rows ..)`
- `not(..)` as a value in a select list. In a filter it works.
- a filter on a query without a table, such as `select(..).filter(..)`
- a `Bool` column or value as a condition, such as `filter(flag)`, `filter(not(flag))` or `filter(true.into_sql::<Bool>())`, on 11.4.7 and 11.2.9 (`where-smallint-column`, `where-bound-value`). CUBRID has no boolean column type, so `Bool` is stored as `SMALLINT`, and the server wants a comparison there. Write `filter(flag.eq(true))` (`where-smallint-column-equals`).

A selected expression with a bound value, such as `select(n + 1)` or `select(sum(n * 2))`, needs cubrid-rs revision `0e490ac` or later (`bound-value-in-expression`, `bound-value-in-aggregate`). The server announces no type for such a column and puts the type in front of each value. Before [cubrid-rs#118](https://github.com/cubrid-lab/cubrid-rs/pull/118) the driver returned the bytes of the value instead of the value.

`FOR UPDATE` works on the server, but Diesel exports no locking types to third-party backends, so `for_update()` does not compile. Use `sql_query` for it.

## Matrix

Results on 11.4.7. Names of tables are shortened, so column numbers in error texts can be larger than the printed statement. A statement followed by `with [1]` was run with 1 bound to its placeholder. To reproduce the matrix, start a disposable server and run the command below. It exits with an error when a case could not be run, when both ways disagree or when a table is left behind.

```bash
cd probes/dialect
cargo run -- cubrid://dba:@localhost:33000/testdb docker exec -i CONTAINER bash -lc 'exec csql "$@" 2>&1' csql
```

| Case | Decides | Statement | Driver | csql |
|---|---|---|---|---|
| `returning-insert` | ReturningClause | `INSERT INTO t (n) VALUES (1) RETURNING id` | **rejected**: -493 Syntax: In line 1, column 43 before ' id' Syntax error: unexpected 'RETURNING', expecting ';' | same |
| `returning-update` | ReturningClause | `UPDATE t SET n = 2 RETURNING n` | **rejected**: -493 Syntax: before '  RETURNING n' invalid relational operator | same |
| `returning-delete` | ReturningClause | `DELETE FROM t RETURNING id` | **rejected**: -493 Syntax: In line 1, column 38 before END OF STATEMENT Syntax error: unexpected 'id', expecting ';' | same |
| `last-insert-id` | ReturningClause (replacement) | `SELECT LAST_INSERT_ID()` | accepted: [1] | same |
| `on-conflict` | OnConflictClause | `INSERT INTO t (id, n) VALUES (1, 1) ON CONFLICT DO NOTHING` | **rejected**: -493 Syntax: In line 1, column 53 before ' DO NOTHING' Syntax error: unexpected 'CONFLICT', expecting DUPLICATE_ | same |
| `on-conflict-target` | OnConflictClause | `INSERT INTO t (id, n) VALUES (1, 1) ON CONFLICT (id) DO UPDATE SET n = 2` | **rejected**: -493 Syntax: In line 1, column 53 before ' (id) DO UPDATE SET n = 2' Syntax error: unexpected 'CONFLICT', expecting DUPLICATE_ | same |
| `on-duplicate-key` | OnConflictClause | `INSERT INTO t (id, n) VALUES (1, 5) ON DUPLICATE KEY UPDATE n = n + 10` | accepted: then [1, 11] | same |
| `on-duplicate-key-values` | OnConflictClause | `INSERT INTO t (id, n) VALUES (1, 5) ON DUPLICATE KEY UPDATE n = VALUES(n)` | **rejected**: -493 Syntax: In line 1, column 78 before '(n)' Syntax error: unexpected 'VALUES', expecting DEFAULT | same |
| `insert-ignore` | OnConflictClause | `INSERT IGNORE INTO t (id, n) VALUES (1, 5)` | **rejected**: -493 Syntax: In line 1, column 8 before ' INTO t (id, n) VALUES (1, 5)' Syntax error: unexpected 'IGNORE' | same |
| `replace-into` | OnConflictClause | `REPLACE INTO t (id, n) VALUES (1, 5)` | accepted | same |
| `default-keyword` | InsertWithDefaultKeyword | `INSERT INTO t (id, n) VALUES (DEFAULT, DEFAULT)` | accepted: then [1, 7] | same |
| `default-keyword-auto-increment` | InsertWithDefaultKeyword | `INSERT INTO t (id, n) VALUES (DEFAULT, 1), (DEFAULT, 2)` | accepted: then [1, 1] [2, 2] | same |
| `default-keyword-not-null-without-default` | InsertWithDefaultKeyword | `INSERT INTO t (id, n) VALUES (DEFAULT, 1)` | **rejected**: -494 Semantic: before ' , n) VALUES (DEFAULT, 1)' Attribute "id" cannot be made NULL. insert into [dba.t] [dba.t] ([dba.... | same |
| `insert-default-values` | DefaultValueClauseForInsert | `INSERT INTO t DEFAULT VALUES` | accepted: then [1, 7] | same |
| `insert-empty-values` | DefaultValueClauseForInsert | `INSERT INTO t () VALUES ()` | **rejected**: -494 Semantic: before '  VALUES ()' The number of attributes(2) and values(0) are not equal. insert into [dba.t] [dba.t] ([dba.... | same |
| `insert-default-only` | DefaultValueClauseForInsert | `INSERT INTO t DEFAULT` | accepted: then [1, 7] | same |
| `multi-row-insert` | BatchInsertSupport | `INSERT INTO t (id, n) VALUES (1, 1), (2, DEFAULT), (3, NULL)` | accepted: then [1, 1] [2, NULL] [3, NULL] | same |
| `insert-select` | insert from select | `INSERT INTO t (id, n) SELECT 1, 2` | accepted | same |
| `update-from` | BatchUpdateSupport | `UPDATE t SET n = v.n FROM (SELECT 1 AS id, 9 AS n) AS v WHERE t.id = v.id` | **rejected**: -493 Syntax: In line 1, column 34 before ' (SELECT 1 AS id, 9 AS n) AS v WHERE t.id = v.id' Syntax error: unexpected 'FROM', expecting ';' | same |
| `update-join` | BatchUpdateSupport | `UPDATE t INNER JOIN u ON t.id = u.id SET t.n = u.n` | accepted: then [1, 9] | same |
| `concat-pipes` | ConcatClause | `SELECT 'x' \|\| 'y'` | accepted: [xy] | same |
| `concat-function` | ConcatClause | `SELECT CONCAT('x', 'y')` | accepted: [xy] | same |
| `select-without-from` | EmptyFromClauseSyntax | `SELECT 1` | accepted: [1] | same |
| `where-without-from` | EmptyFromClauseSyntax | `SELECT 1 WHERE 1 = 1` | **rejected**: -493 Syntax: In line 1, column 10 before ' 1 = 1' Syntax error: unexpected 'WHERE', expecting ';' | same |
| `exists-as-value` | ExistsSyntax | `SELECT EXISTS (SELECT 1 FROM t)` | **rejected**: -493 Syntax: In line 1, column 8 before ' (SELECT 1 FROM t)' Syntax error: unexpected 'EXISTS' | same |
| `exists-in-parentheses-as-value` | ExistsSyntax | `SELECT (EXISTS (SELECT 1 FROM t))` | accepted: [0] | same |
| `exists-in-parentheses-in-where` | ExistsSyntax | `SELECT 1 FROM db_root WHERE NOT ((EXISTS (SELECT 1 FROM t)))` | accepted: [1] | same |
| `exists-in-case` | ExistsSyntax | `SELECT (CASE WHEN EXISTS (SELECT 1 FROM t) THEN 1 ELSE 0 END = 1)` | accepted: [0] | same |
| `exists-in-case-in-where` | ExistsSyntax | `SELECT 1 FROM db_root WHERE NOT (CASE WHEN EXISTS (SELECT 1 FROM t) THEN 1 ELSE 0 END = 1)` | accepted: [1] | same |
| `exists-in-where` | ExistsSyntax | `SELECT 1 FROM t WHERE EXISTS (SELECT 1 FROM t)` | accepted | same |
| `not-in-parentheses-as-value` | Bool expressions in a select list | `SELECT (NOT (1 = 1)), ((1 = 1) AND (1 = 2))` | accepted: [0, 0] | same |
| `comparison-as-value` | Bool expressions in a select list | `SELECT 1 = 1, 1 = 2, NULL = 1` | accepted: [1, 0, NULL] | same |
| `logic-as-value` | Bool expressions in a select list | `SELECT (1 = 1) AND (1 = 2), NOT (1 = 1), 1 IN (1, 2), 'a' LIKE 'a%'` | **rejected**: -493 Syntax: In line 1, column 16 before ' (1 = 2), NOT (1 = 1), 1 IN (1, 2), 'a' LIKE 'a%'' Syntax error: unexpected 'AND', expecting ';' | same |
| `in-list` | ArrayComparison | `SELECT 1 FROM db_root WHERE 1 IN (1, 2, 3)` | accepted: [1] | same |
| `in-empty-list` | ArrayComparison | `SELECT 1 FROM db_root WHERE 1 IN ()` | **rejected**: -493 Syntax: In line 1, column 35 before END OF STATEMENT Syntax error: unexpected ')', expecting SELECT or VALUE or VALUES or '(' | same |
| `in-parenthesized-subquery` | ArrayComparison | `SELECT 1 FROM t WHERE id IN (SELECT id FROM t)` | accepted | same |
| `in-single-value` | ArrayComparison | `SELECT 1 FROM db_root WHERE 1 IN (1)` | accepted: [1] | same |
| `one-equals-zero` | filter for an empty list | `SELECT 1 FROM db_root WHERE 1=0` | accepted | same |
| `table-alias-as` | AliasSyntax | `SELECT a.id FROM t AS a INNER JOIN t AS b ON a.id = b.id` | accepted | same |
| `parenthesized-join` | joins as Diesel nests them | `SELECT t.id FROM (t INNER JOIN u ON (t.id = u.id))` | accepted | same |
| `nested-parenthesized-join` | joins as Diesel nests them | `SELECT t.id FROM ((t INNER JOIN u ON (t.id = u.id)) LEFT OUTER JOIN u AS w ON (w.id = t.id))` | accepted | same |
| `flat-join` | joins as Diesel nests them | `SELECT t.id FROM t INNER JOIN u ON (t.id = u.id) LEFT OUTER JOIN u AS w ON (w.id = t.id)` | accepted | same |
| `limit-offset` | SelectStatementSyntax | `SELECT id FROM t ORDER BY id LIMIT 1 OFFSET 1` | accepted: [2] | same |
| `limit-only` | SelectStatementSyntax | `SELECT id FROM t LIMIT 1` | accepted | same |
| `limit-comma` | SelectStatementSyntax | `SELECT id FROM t LIMIT 1, 1` | accepted | same |
| `offset-only` | SelectStatementSyntax | `SELECT id FROM t OFFSET 1` | **rejected**: -493 Syntax: In line 1, column 38 before END OF STATEMENT Syntax error: unexpected '1', expecting ';' | same |
| `limit-max-bigint` | SelectStatementSyntax | `SELECT id FROM t ORDER BY id LIMIT 9223372036854775807 OFFSET 1` | accepted: [2] [3] | same |
| `limit-max-bigint-bound-offset` | SelectStatementSyntax | `SELECT id FROM t ORDER BY id LIMIT 9223372036854775807 OFFSET ? with [1]` | **rejected**: -458 Overflow occurred in addition context. | same |
| `limit-half-bigint-bound-offset` | SelectStatementSyntax | `SELECT id FROM t ORDER BY id LIMIT 4611686018427387904 OFFSET ? with [1]` | accepted: [2] [3] | same |
| `limit-half-bigint-largest-offset` | SelectStatementSyntax | `SELECT id FROM t ORDER BY id LIMIT 4611686018427387904 OFFSET ? with [4611686018427387903]` | accepted | same |
| `limit-half-bigint-offset-too-large` | SelectStatementSyntax | `SELECT id FROM t ORDER BY id LIMIT 4611686018427387904 OFFSET ? with [4611686018427387904]` | **rejected**: -458 Overflow occurred in addition context. | same |
| `limit-and-offset-bound` | SelectStatementSyntax | `SELECT id FROM t ORDER BY id LIMIT ? OFFSET ? with [1, 1]` | accepted: [2] | same |
| `delete-limit` | SelectStatementSyntax | `DELETE FROM t LIMIT 1` | accepted | same |
| `for-update` | locking clause | `SELECT id FROM t FOR UPDATE` | accepted | same |
| `for-update-skip-locked` | locking clause | `SELECT id FROM t FOR UPDATE SKIP LOCKED` | **rejected**: -493 Syntax: In line 1, column 42 before ' LOCKED' Syntax error: unexpected 'SKIP' | same |
| `for-share` | locking clause | `SELECT id FROM t FOR SHARE` | **rejected**: -493 Syntax: In line 1, column 35 before END OF STATEMENT Syntax error: unexpected 'SHARE', expecting UPDATE | same |
| `select-distinct` | DISTINCT | `SELECT DISTINCT n FROM t` | accepted | same |
| `union-parenthesized` | combinations | `(SELECT 1) UNION ALL (SELECT 2)` | accepted: [1] [2] | same |
| `union-subselect` | combinations | `SELECT * FROM (SELECT 1) UNION SELECT * FROM (SELECT 2)` | accepted: [1] [2] | same |
| `except` | combinations | `(SELECT 1) EXCEPT (SELECT 2)` | accepted: [1] | same |
| `intersect` | combinations | `(SELECT 1) INTERSECT (SELECT 1)` | accepted: [1] | same |
| `quote-double` | identifier quoting | `INSERT INTO "t" ("select", "from") VALUES (1, 2)` | accepted | same |
| `quote-backtick` | identifier quoting | `INSERT INTO &#96;t&#96; (&#96;select&#96;, &#96;from&#96;) VALUES (1, 2)` | accepted | same |
| `quote-embedded-double` | identifier quoting | `SELECT 1 AS "a""b"` | accepted: [1] | same |
| `quote-embedded-backtick` | identifier quoting | `SELECT 1 AS &#96;a&#96;&#96;b&#96;` | accepted: [1] | same |
| `quote-backtick-in-double` | identifier quoting | `SELECT 1 AS "a&#96;b"` | accepted: [1] | same |
| `quote-double-in-backtick` | identifier quoting | `SELECT 1 AS &#96;a"b&#96;` | accepted: [1] | same |
| `quote-case` | identifier quoting | `SELECT "mixedcase" FROM t` | accepted | same |
| `quote-qualified` | identifier quoting | `SELECT &#96;t&#96;.&#96;id&#96; FROM &#96;dba&#96;.&#96;t&#96;` | accepted | same |
| `quote-dot-in-one-identifier` | identifier quoting | `SELECT id FROM &#96;dba.t&#96;` | accepted | same |
| `cast-boolean` | Bool | `SELECT CAST(1 AS BOOLEAN)` | **rejected**: -493 Syntax: invalid use of cast   CAST ( expression AS data_type ) | same |
| `literal-true` | Bool | `SELECT TRUE, FALSE` | accepted: [1, 0] | same |
| `is-null-as-value` | Bool expressions in a select list | `SELECT NULL IS NULL` | accepted: [1] | same |
| `where-integer` | Bool | `SELECT 1 FROM db_root WHERE 1` | **rejected**: -493 Syntax: operand must be logical expression. | same |
| `where-smallint-column` | Bool | `SELECT id FROM t WHERE flag` | **rejected**: -493 Syntax: operand must be logical expression. | same |
| `where-bound-value` | Bool | `SELECT 1 FROM db_root WHERE ? with [1]` | **rejected**: -493 Syntax: operand must be logical expression. | same |
| `where-smallint-column-equals` | Bool | `SELECT id FROM t WHERE flag = ? with [1]` | accepted: [1] | same |
| `where-bit-compare` | Bool | `SELECT 1 FROM db_root WHERE 1 = TRUE` | accepted: [1] | same |
| `create-boolean` | Bool | `CREATE TABLE t (b BOOLEAN)` | **rejected**: -493 Syntax: In line 1, column 32 before END OF STATEMENT Syntax error: unexpected 'BOOLEAN' | same |
| `null-safe-equal` | IS NOT DISTINCT FROM | `SELECT 1 FROM db_root WHERE NULL <=> NULL` | accepted: [1] | same |
| `is-not-distinct-from` | IS NOT DISTINCT FROM | `SELECT 1 FROM db_root WHERE NULL IS NOT DISTINCT FROM NULL` | **rejected**: -493 Syntax: In line 1, column 41 before ' FROM NULL' Syntax error: unexpected 'DISTINCT', expecting Null | same |
| `like-escape` | LIKE ESCAPE | `SELECT 1 FROM db_root WHERE 'a%b' LIKE 'a!%b' ESCAPE '!'` | accepted: [1] | same |
| `backslash-literal` | string literals | `SELECT 'a\b', CHAR_LENGTH('a\b')` | accepted: [a\b, 3] | same |
| `count-star` | aggregates | `SELECT COUNT(*) FROM t` | accepted: [0] | same |
| `count-star-type` | aggregates | `SELECT TYPEOF(COUNT(*)) FROM t` | accepted: [bigint] | same |
| `group-by-having` | aggregates | `SELECT n, COUNT(id) FROM t GROUP BY n HAVING COUNT(id) > 0` | accepted | same |
| `sum-type` | aggregates | `SELECT SUM(n), AVG(n), MAX(n) FROM t` | accepted: [3, 1.5, 2] | same |
| `bound-value-in-expression` | values bound inside a selected expression | `SELECT n + ? FROM t ORDER BY id with [1]` | accepted: [2] [3] | same |
| `bound-value-in-aggregate` | values bound inside a selected expression | `SELECT SUM(n * ?) FROM t with [2]` | accepted: [6] | same |
| `aggregate-filter` | AggregateFunctionExpressions | `SELECT COUNT(id) FILTER (WHERE n > 1) FROM t` | **rejected**: -493 Syntax: before '  FILTER (WHERE n > 1) FROM t' invalid relational operator | same |
| `aggregate-order` | AggregateFunctionExpressions | `SELECT SUM(n ORDER BY id) FROM t` | **rejected**: -493 Syntax: In line 1, column 14 before ' BY id) FROM t' Syntax error: unexpected 'ORDER', expecting ')' | same |
| `window-over` | window functions | `SELECT SUM(n) OVER (PARTITION BY id ORDER BY n) FROM t` | accepted | same |
| `window-empty-over` | BuiltInWindowFunctionRequireOrder | `SELECT ROW_NUMBER() OVER () FROM t` | accepted | same |
| `window-rank-empty-over` | BuiltInWindowFunctionRequireOrder | `SELECT RANK() OVER () FROM t` | accepted | same |
| `window-frame-rows` | WindowFrameClauseGroupSupport | `SELECT SUM(n) OVER (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) FROM t` | **rejected**: -493 Syntax: In line 1, column 33 before ' BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) FROM t' Syntax error: unexpected 'ROWS', expecting ')' | same |
| `window-frame-groups` | WindowFrameClauseGroupSupport | `SELECT SUM(n) OVER (ORDER BY id GROUPS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) FROM t` | **rejected**: -493 Syntax: In line 1, column 33 before ' BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) FROM t' Syntax error: unexpected 'GROUPS', expecting ')' | same |
| `window-frame-exclude` | WindowFrameExclusionSupport | `SELECT SUM(n) OVER (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW EXCLUDE TIES) FROM t` | **rejected**: -493 Syntax: In line 1, column 33 before ' BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW EXCLUDE TIES) FRO...' Syntax error: unexpected 'ROWS', expecting ')' | same |
| `named-parameter` | SqlFunctionParameterNotation | `SELECT CONCAT(a => 'x', b => 'y')` | **rejected**: -493 Syntax: In line 1, column 18 before ' 'x', b => 'y')' Syntax error: unexpected '>' | same |
| `savepoint-rollback` | savepoints | `ROLLBACK TO SAVEPOINT diesel_savepoint_1` | accepted: then [1] | same |
| `savepoint-release` | savepoints | `RELEASE SAVEPOINT diesel_savepoint_1` | **rejected**: -493 Syntax: In line 1, column 1 before ' SAVEPOINT diesel_savepoint_1' Syntax error: unexpected 'RELEASE', expecting SELECT or VALUE or VALUES or '(' | same |
| `savepoint-same-name` | savepoints | `ROLLBACK TO SAVEPOINT diesel_savepoint_1` | accepted: then [1] | same |
| `savepoint-twice` | savepoints | `ROLLBACK TO SAVEPOINT diesel_savepoint_1` | accepted | same |
| `savepoint-unknown` | savepoints | `ROLLBACK TO SAVEPOINT never_created` | **rejected**: -550 Unknown savepoint name never_created | same |
| `begin` | transactions | `BEGIN` | **rejected**: -493 Syntax: In line 1, column 1 before END OF STATEMENT Syntax error: unexpected 'BEGIN', expecting SELECT or VALUE or VALUES or '(' | same |
| `start-transaction` | transactions | `START TRANSACTION` | **rejected**: -493 Syntax: In line 1, column 1 before ' TRANSACTION' Syntax error: unexpected 'START', expecting SELECT or VALUE or VALUES or '(' | same |
| `ddl-rollback` | transactional DDL | `ROLLBACK` | accepted: then [0] | same |
| `multiple-statements` | batch_execute | `INSERT INTO t (id) VALUES (1); INSERT INTO t (id) VALUES (2)` | accepted: then [1] [2] | same |
