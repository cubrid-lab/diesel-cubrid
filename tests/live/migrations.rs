use diesel::connection::SimpleConnection;
use diesel::migration::{Migration, MigrationConnection, MigrationSource};
use diesel::prelude::*;
use diesel_cubrid::Cubrid;
use diesel_migrations::{
    EmbeddedMigrations, FileBasedMigrations, MigrationHarness, embed_migrations,
};

use crate::connect;

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("tests/migrations");
const FAILING: EmbeddedMigrations = embed_migrations!("tests/failing_migrations");

fn tables(conn: &mut diesel_cubrid::CubridConnection) -> Vec<String> {
    diesel::table! {
        db_class (class_name) {
            class_name -> Text,
        }
    }
    db_class::table
        .select(db_class::class_name)
        .filter(db_class::class_name.like("dc_mig_%"))
        .order(db_class::class_name)
        .load(conn)
        .unwrap()
}

/// The version table is shared by every migration, so all cases run in one test.
#[test]
#[ignore = "needs CUBRID_TEST_URL"]
fn migrations() {
    let conn = &mut connect();
    assert_eq!(tables(conn), [""; 0], "left over from an interrupted run");
    conn.setup().unwrap();
    conn.setup().unwrap();

    assert!(conn.has_pending_migration(MIGRATIONS).unwrap());
    let run: Vec<String> =
        conn.run_pending_migrations(MIGRATIONS).unwrap().iter().map(|v| v.to_string()).collect();
    assert_eq!(run, ["00000000000001", "00000000000002"]);
    assert_eq!(tables(conn), ["dc_mig_one", "dc_mig_two"]);
    assert!(!conn.has_pending_migration(MIGRATIONS).unwrap());
    assert!(conn.run_pending_migrations(MIGRATIONS).unwrap().is_empty());
    assert_eq!(conn.applied_migrations().unwrap().len(), 2);

    conn.revert_last_migration(MIGRATIONS).unwrap();
    assert_eq!(tables(conn), ["dc_mig_one"]);

    // The second statement of this migration fails. CREATE TABLE belongs to the transaction,
    // so nothing of the migration remains and it is not recorded.
    let failing: Vec<Box<dyn Migration<Cubrid>>> = FAILING.migrations().unwrap();
    let error = conn.run_migration(&failing[0]).unwrap_err();
    assert!(error.to_string().contains("00000000000003_fails"), "{error}");
    assert_eq!(tables(conn), ["dc_mig_one"]);
    assert_eq!(conn.applied_migrations().unwrap().len(), 1);

    // The same migrations read from files at run time.
    let files = || FileBasedMigrations::from_path("tests/migrations").unwrap();
    assert_eq!(conn.run_pending_migrations(files()).unwrap().len(), 1);
    assert_eq!(tables(conn), ["dc_mig_one", "dc_mig_two"]);
    conn.revert_all_migrations(files()).unwrap();
    assert_eq!(tables(conn), [""; 0]);
    conn.batch_execute("DROP TABLE __diesel_schema_migrations").unwrap();
}
