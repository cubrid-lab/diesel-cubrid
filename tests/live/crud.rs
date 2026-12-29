use diesel::connection::SimpleConnection;
use diesel::dsl::{count_star, exists, max, not, sum};
use diesel::prelude::*;

use crate::{Tables, connect};

diesel::table! {
    #[sql_name = "dc_crud_authors"]
    authors (id) {
        id -> Integer,
        name -> Text,
        age -> Nullable<Integer>,
    }
}

diesel::table! {
    #[sql_name = "dc_crud_books"]
    books (id) {
        id -> Integer,
        author_id -> Integer,
        title -> Text,
    }
}

diesel::table! {
    #[sql_name = "dc_quoted"]
    quoted (id) {
        id -> Integer,
        #[sql_name = "select"]
        keyword -> Text,
        #[sql_name = "a`b"]
        backtick -> Text,
        #[sql_name = "c\"d"]
        double_quote -> Text,
    }
}

diesel::table! {
    #[sql_name = "dc_defaults"]
    defaults (id) {
        id -> Integer,
        n -> Integer,
    }
}

diesel::joinable!(books -> authors (author_id));
diesel::allow_tables_to_appear_in_same_query!(authors, books);

#[derive(Debug, PartialEq, Queryable, Selectable, Insertable, AsChangeset, Identifiable)]
#[diesel(table_name = authors)]
struct Author {
    id: i32,
    name: String,
    age: Option<i32>,
}

/// One table is created per test process; the tests of this module share it in one test.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn crud() {
    let _tables = Tables::create(&[
        ("dc_crud_authors", "id INT PRIMARY KEY, name VARCHAR(50) NOT NULL, age INT"),
        ("dc_crud_books", "id INT PRIMARY KEY, author_id INT NOT NULL, title VARCHAR(50) NOT NULL"),
    ]);
    let conn = &mut connect();

    // One row, several rows, and a batch in which one row leaves a column to its default.
    let ada = Author { id: 1, name: "Ada".into(), age: Some(36) };
    assert_eq!(diesel::insert_into(authors::table).values(&ada).execute(conn), Ok(1));
    let more = [
        Author { id: 2, name: "Grace".into(), age: Some(85) },
        Author { id: 3, name: "세종".into(), age: None },
    ];
    assert_eq!(diesel::insert_into(authors::table).values(&more).execute(conn), Ok(2));
    let batch = vec![
        (authors::id.eq(4), authors::name.eq("Edsger"), Some(authors::age.eq(72))),
        (authors::id.eq(5), authors::name.eq("Barbara"), None),
    ];
    assert_eq!(diesel::insert_into(authors::table).values(batch).execute(conn), Ok(2));
    let book = |id: i32, author: i32, title: &'static str| {
        (books::id.eq(id), books::author_id.eq(author), books::title.eq(title))
    };
    diesel::insert_into(books::table)
        .values(vec![book(1, 1, "Notes"), book(2, 2, "Compilers"), book(3, 2, "COBOL")])
        .execute(conn)
        .unwrap();

    // Reading.
    assert_eq!(authors::table.find(1).select(Author::as_select()).first(conn), Ok(ada));
    assert_eq!(
        authors::table.find(99).select(Author::as_select()).first(conn).optional(),
        Ok(None)
    );
    let names = |rows: QueryResult<Vec<String>>| rows.unwrap().join(",");
    let by_id = || authors::table.select(authors::name).order(authors::id);
    assert_eq!(names(by_id().load(conn)), "Ada,Grace,세종,Edsger,Barbara");
    assert_eq!(names(by_id().limit(2).load(conn)), "Ada,Grace");
    assert_eq!(names(by_id().offset(3).load(conn)), "Edsger,Barbara");
    assert_eq!(names(by_id().limit(2).offset(1).load(conn)), "Grace,세종");
    assert_eq!(names(by_id().into_boxed().offset(4).load(conn)), "Barbara");
    assert_eq!(names(by_id().filter(authors::age.is_null()).load(conn)), "세종,Barbara");
    assert_eq!(names(by_id().filter(authors::age.gt(50)).load(conn)), "Grace,Edsger");
    assert_eq!(names(by_id().filter(authors::id.eq_any([1, 4])).load(conn)), "Ada,Edsger");
    assert_eq!(names(by_id().filter(authors::id.eq_any(Vec::<i32>::new())).load(conn)), "");
    assert_eq!(names(by_id().filter(authors::name.like("%ar%")).load(conn)), "Barbara");
    assert_eq!(names(by_id().filter(authors::name.not_like("%r%")).load(conn)), "Ada,세종");
    assert_eq!(names(by_id().filter(authors::id.between(2, 3)).load(conn)), "Grace,세종");
    assert_eq!(
        names(
            by_id()
                .filter(authors::name.eq("Ada").or(authors::age.eq(72)).and(authors::id.ne(1)))
                .load(conn)
        ),
        "Edsger"
    );
    assert_eq!(
        names(by_id().filter(authors::id.lt(3)).select(authors::name.concat("!")).load(conn)),
        "Ada!,Grace!"
    );
    assert_eq!(
        authors::table.select(authors::id).distinct().order(authors::id.desc()).load(conn),
        Ok(vec![5, 4, 3, 2, 1])
    );

    // EXISTS in a filter and as a value.
    let has_book = books::table.filter(books::author_id.eq(authors::id));
    assert_eq!(names(by_id().filter(exists(has_book)).load(conn)), "Ada,Grace");
    assert_eq!(names(by_id().filter(not(exists(has_book))).load(conn)), "세종,Edsger,Barbara");
    assert_eq!(
        diesel::select(exists(authors::table.filter(authors::id.eq(1)))).get_result(conn),
        Ok(true)
    );
    assert_eq!(
        diesel::select(exists(authors::table.filter(authors::id.eq(99)))).get_result(conn),
        Ok(false)
    );

    // Aggregates and grouping.
    assert_eq!(authors::table.count().get_result(conn), Ok(5));
    assert_eq!(authors::table.select(sum(authors::age)).get_result(conn), Ok(Some(193_i64)));
    assert_eq!(authors::table.select(max(authors::age)).get_result(conn), Ok(Some(85)));
    let empty = authors::table.filter(authors::id.gt(99));
    assert_eq!(empty.select(sum(authors::age)).get_result(conn), Ok(None::<i64>));
    assert_eq!(
        books::table
            .group_by(books::author_id)
            .select((books::author_id, count_star()))
            .having(count_star().gt(1))
            .load(conn),
        Ok(vec![(2, 2_i64)])
    );

    // Joins.
    let titles = authors::table
        .inner_join(books::table)
        .select((authors::name, books::title))
        .order(books::id)
        .load::<(String, String)>(conn)
        .unwrap();
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(titles, [pair("Ada", "Notes"), pair("Grace", "Compilers"), pair("Grace", "COBOL")]);
    let left: Vec<(i32, Option<String>)> = authors::table
        .left_join(books::table)
        .select((authors::id, books::title.nullable()))
        .filter(books::id.nullable().is_null())
        .order(authors::id)
        .load(conn)
        .unwrap();
    assert_eq!(left, [(3, None), (4, None), (5, None)]);
    let other = diesel::alias!(authors as other);
    let older: Vec<(String, String)> = authors::table
        .inner_join(other.on(other.field(authors::age).gt(authors::age)))
        .select((authors::name, other.field(authors::name)))
        .filter(authors::id.eq(4))
        .load(conn)
        .unwrap();
    assert_eq!(older, [pair("Edsger", "Grace")]);

    // Writing.
    let everyone = diesel::update(authors::table).set(authors::age.eq(authors::age + 1));
    assert_eq!(everyone.execute(conn), Ok(5));
    assert_eq!(authors::table.find(1).select(authors::age).first(conn), Ok(Some(37)));
    let sejong = Author { id: 3, name: "이도".into(), age: Some(52) };
    assert_eq!(diesel::update(&sejong).set(&sejong).execute(conn), Ok(1));
    assert_eq!(authors::table.find(3).first(conn), Ok(sejong));
    assert_eq!(
        diesel::update(authors::table.find(99)).set(authors::name.eq("x")).execute(conn),
        Ok(0)
    );
    let copied = books::table
        .filter(books::id.eq(1))
        .select((books::id + 100, books::author_id, books::title))
        .insert_into(books::table)
        .into_columns((books::id, books::author_id, books::title));
    assert_eq!(copied.execute(conn), Ok(1));
    assert_eq!(diesel::delete(books::table.filter(books::author_id.eq(2))).execute(conn), Ok(2));
    assert_eq!(books::table.select(books::id).order(books::id).load(conn), Ok(vec![1, 101]));
    assert_eq!(diesel::delete(books::table).execute(conn), Ok(2));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn combined_queries() {
    use diesel::query_dsl::positional_order_dsl::PositionalOrderDsl;
    use diesel::sql_types::Integer;
    let conn = &mut connect();
    let v = |value: &str| diesel::select(diesel::dsl::sql::<Integer>(value));
    let ones = || v("1").union_all(v("1"));
    assert_eq!(v("1").union(v("1")).load(conn), Ok(vec![1]));
    assert_eq!(ones().load(conn), Ok(vec![1, 1]));
    assert_eq!(ones().except(v("2")).load(conn), Ok(vec![1]));
    assert_eq!(ones().except_all(v("1")).load(conn), Ok(vec![1]));
    assert_eq!(ones().intersect(ones()).load(conn), Ok(vec![1]));
    assert_eq!(ones().intersect_all(ones()).load(conn), Ok(vec![1, 1]));
    // Combined from left to right, although INTERSECT binds tighter without parentheses.
    assert_eq!(v("1").union(v("2")).intersect(v("2")).load(conn), Ok(vec![2]));
    // Order, limit and offset apply to the combined rows.
    let ordered = || v("2").union(v("3")).union(v("1")).positional_order_by(1);
    assert_eq!(ordered().load(conn), Ok(vec![1, 2, 3]));
    assert_eq!(ordered().limit(1).offset(1).load(conn), Ok(vec![2]));
    assert_eq!(ordered().offset(1).load(conn), Ok(vec![2, 3]));
}

/// Things that compile but that the server rejects. `docs/SUPPORT_MATRIX.md` lists them.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn known_gaps_are_syntax_errors() {
    use diesel::dsl::{frame, sql};
    use diesel::sql_types::Integer;
    let conn = &mut connect();
    let one = || sql::<Integer>("1");
    let rows = frame::Rows.frame_start_with(frame::UnboundedPreceding);
    let results = [
        diesel::select(sum(one()).over().frame_by(rows)).execute(conn),
        diesel::select(not(one().eq(1))).execute(conn),
        diesel::select(one()).filter(one().eq(1)).execute(conn),
    ];
    for result in results {
        assert!(result.unwrap_err().to_string().ends_with("(CUBRID error -493)"));
    }
}

/// A `Bool` is stored as a `SMALLINT`. CUBRID 11.2 and 11.4 reject a number as a condition,
/// 10.2 and 11.0 accept it. `docs/SUPPORT_MATRIX.md` says to compare instead.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn a_boolean_as_a_condition_needs_a_comparison() {
    use diesel::IntoSql;
    use diesel::sql_types::Bool;
    diesel::table! {
        #[sql_name = "dc_flags"]
        flags (id) {
            id -> Integer,
            flag -> Bool,
        }
    }
    let _tables = Tables::create(&[("dc_flags", "id INT PRIMARY KEY, flag SMALLINT")]);
    let conn = &mut connect();
    let rows =
        vec![(flags::id.eq(1), flags::flag.eq(true)), (flags::id.eq(2), flags::flag.eq(false))];
    diesel::insert_into(flags::table).values(rows).execute(conn).unwrap();
    let ids = || flags::table.select(flags::id).order(flags::id);

    assert_eq!(ids().filter(flags::flag.eq(true)).load(conn), Ok(vec![1]));
    assert_eq!(ids().filter(not(flags::flag.eq(true))).load(conn), Ok(vec![2]));
    let results: [(QueryResult<Vec<i32>>, &[i32]); 3] = [
        (ids().filter(flags::flag).load(conn), &[1]),
        (ids().filter(not(flags::flag)).load(conn), &[2]),
        (ids().filter(true.into_sql::<Bool>()).load(conn), &[1, 2]),
    ];
    for (result, accepted) in results {
        match result {
            Ok(ids) => assert_eq!(ids, accepted),
            Err(error) => assert!(error.to_string().ends_with("(CUBRID error -493)"), "{error}"),
        }
    }
}

/// A server defect, seen on 10.2, 11.0, 11.2 and 11.4: when an index serves `GROUP BY`, an
/// aggregate over an expression without a type ignores every row. A type avoids it.
/// `docs/SUPPORT_MATRIX.md` warns about it.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn known_gap_grouped_aggregates_over_bound_values() {
    use diesel::dsl::{count, sql};
    use diesel::sql_types::{Integer, Nullable};
    diesel::table! {
        #[sql_name = "dc_grouped"]
        grouped (id) {
            id -> Integer,
            n -> Integer,
        }
    }
    let _tables = Tables::create(&[("dc_grouped", "id INT PRIMARY KEY, n INT")]);
    let conn = &mut connect();
    let rows = vec![(grouped::id.eq(1), grouped::n.eq(5)), (grouped::id.eq(2), grouped::n.eq(7))];
    diesel::insert_into(grouped::table).values(rows).execute(conn).unwrap();

    // `id` has an index. The right answers are 6 and 8, and 1 and 1.
    let by_id = || grouped::table.group_by(grouped::id).order(grouped::id);
    assert_eq!(by_id().select(sum(grouped::n + 1)).load(conn), Ok(vec![None::<i64>, None]));
    assert_eq!(by_id().select(count(grouped::n + 1)).load(conn), Ok(vec![0_i64, 0]));

    let big_enough = by_id().select(grouped::id).having(sum(grouped::n + 1).gt(1));
    assert_eq!(big_enough.load(conn), Ok(Vec::<i32>::new()));

    // `n` has none.
    let by_n = grouped::table.group_by(grouped::n).order(grouped::n);
    assert_eq!(by_n.select(sum(grouped::n + 1)).load(conn), Ok(vec![Some(6_i64), Some(8)]));

    let typed = sql::<Nullable<Integer>>("SUM(n + CAST(").bind::<Integer, _>(1).sql(" AS INT))");
    assert_eq!(by_id().select(typed).load(conn), Ok(vec![Some(6), Some(8)]));
}

/// More rows than the driver fetches at once.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn large_result() {
    diesel::table! {
        #[sql_name = "dc_large"]
        large (id) {
            id -> Integer,
            body -> Text,
        }
    }
    let _tables = Tables::create(&[("dc_large", "id INT PRIMARY KEY, body VARCHAR(1000)")]);
    let conn = &mut connect();
    let body = "x".repeat(900);
    for start in [0, 1000, 2000] {
        let rows: Vec<_> =
            (start..start + 1000).map(|id| (large::id.eq(id), large::body.eq(&body))).collect();
        assert_eq!(diesel::insert_into(large::table).values(&rows).execute(conn), Ok(1000));
    }
    let rows: Vec<(i32, String)> = large::table.order(large::id).load(conn).unwrap();
    assert!(rows.iter().map(|row| row.0).eq(0..3000));
    assert!(rows.iter().all(|row| row.1 == body));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn identifiers_with_keywords_and_quotes() {
    let columns = "id INT PRIMARY KEY, `select` VARCHAR(9), `a``b` VARCHAR(9), `c\"d` VARCHAR(9)";
    let _tables = Tables::create(&[("dc_quoted", columns)]);
    let conn = &mut connect();
    let row = (1, "k".to_owned(), "b".to_owned(), "d".to_owned());
    diesel::insert_into(quoted::table)
        .values(&vec![(
            quoted::id.eq(row.0),
            quoted::keyword.eq(&row.1),
            quoted::backtick.eq(&row.2),
            quoted::double_quote.eq(&row.3),
        )])
        .execute(conn)
        .unwrap();
    assert_eq!(quoted::table.filter(quoted::backtick.eq("b")).first(conn), Ok(row));
}

#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn default_values() {
    let _tables =
        Tables::create(&[("dc_defaults", "id INT AUTO_INCREMENT PRIMARY KEY, n INT DEFAULT 7")]);
    let conn = &mut connect();
    assert_eq!(diesel::insert_into(defaults::table).default_values().execute(conn), Ok(1));
    assert_eq!(defaults::table.first(conn), Ok((1, 7)));
}

/// A batch runs as one unit: when a statement fails, the earlier ones leave no trace.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn batch_execute_runs_every_statement_or_none() {
    let _tables = Tables::create(&[("dc_batch", "id INT PRIMARY KEY")]);
    let conn = &mut connect();
    diesel::table! {
        #[sql_name = "dc_batch"]
        batch (id) {
            id -> Integer,
        }
    }
    let ids =
        |conn: &mut _| batch::table.select(batch::id).order(batch::id).load::<i32>(conn).unwrap();
    conn.batch_execute("INSERT INTO dc_batch VALUES (1); INSERT INTO dc_batch VALUES (2);")
        .unwrap();
    assert_eq!(ids(conn), [1, 2]);
    conn.batch_execute("INSERT INTO dc_batch VALUES (3); INSERT INTO dc_batch VALUES (1)")
        .unwrap_err();
    assert_eq!(ids(conn), [1, 2]);
}

/// A backslash has no meaning in a pattern until `escape` gives it one.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn like_with_and_without_an_escape_character() {
    diesel::table! {
        #[sql_name = "dc_like"]
        like (id) {
            id -> Integer,
            name -> Text,
        }
    }
    let _tables = Tables::create(&[("dc_like", "id INT PRIMARY KEY, name VARCHAR(20)")]);
    let conn = &mut connect();
    let rows = vec![(1, "50%"), (2, "50x"), (3, "50\\x")];
    let rows: Vec<_> = rows.into_iter().map(|r| (like::id.eq(r.0), like::name.eq(r.1))).collect();
    diesel::insert_into(like::table).values(rows).execute(conn).unwrap();
    let ids = || like::table.select(like::id).order(like::id);
    assert_eq!(ids().filter(like::name.like("50\\%")).load(conn), Ok(vec![3]));
    assert_eq!(ids().filter(like::name.like("50\\%").escape('\\')).load(conn), Ok(vec![1]));
    assert_eq!(ids().filter(like::name.like("50!%").escape('!')).load(conn), Ok(vec![1]));
}
