#!/usr/bin/env bash
# Build and run a new project that depends on this crate, with the Rust version that
# Cargo.toml declares. The project is outside the repository and has its own Cargo.lock. It
# gets only the files that `cargo package` would pack. No database is needed.
#
# `cargo package` itself cannot run yet, because the cubrid-rs crates are not on crates.io
# (docs/RELEASING.md).
#
# Usage: scripts/check_consumer.sh   (with the declared Rust version active)
set -euo pipefail

root=$(realpath "$(dirname "$0")/..")
manifest="$root/Cargo.toml"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

declared=$(sed -n 's/^rust-version = "\(.*\)"$/\1/p' "$manifest")
diesel=$(sed -n 's/^diesel = { version = "\([^"]*\)".*/\1/p' "$manifest")
migrations=$(sed -n 's/^diesel_migrations = "\(.*\)"$/\1/p' "$manifest")
features=$(awk '/^\[/ { on = ($0 == "[features]") } on && / = / && $1 != "default" { print $1 }' \
    "$manifest" | paste -sd,)
[[ -n "$declared" && -n "$diesel" && -n "$migrations" && -n "$features" ]]

rustc --version
[[ "$(rustc --version)" == "rustc $declared."* ]] || { echo "want Rust $declared" >&2; exit 1; }

mkdir "$work/diesel-cubrid"
# Cargo adds the first two itself.
(cd "$root" && cargo package --list --allow-dirty) |
    grep -vxE '\.cargo_vcs_info\.json|Cargo\.toml\.orig' |
    tar -C "$root" -cf - -T - | tar -C "$work/diesel-cubrid" -xf -

# Compares the output of the program on standard input with the last argument.
consumer() {
    local name=$1 features=$2 expected=$3
    echo "== $name: ${features:-no features}"
    cargo new --quiet "$work/$name"
    cd "$work/$name"
    cat > src/main.rs
    cargo add --quiet "diesel@$diesel" --no-default-features
    cargo add --quiet --path "$work/diesel-cubrid" ${features:+--features "$features"}
    if [[ -n "$features" ]]; then
        cargo add --quiet chrono --no-default-features
        cargo add --quiet "diesel_migrations@$migrations"
        # docs/SUPPORT_MATRIX.md tells users of Rust 1.88 to do the same.
        cargo update --quiet scheduled-thread-pool --precise 0.2.7
    fi
    cargo run --quiet > output
    diff <(echo "$expected") output
    cargo tree --depth 1 --edges normal
}

# shellcheck disable=SC2016
consumer plain "" '`users`.`name` = ?' <<'RUST'
use diesel::prelude::*;
use diesel_cubrid::{Cubrid, CubridConnection};

diesel::table! {
    users (id) {
        id -> Integer,
        name -> Text,
    }
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = users, check_for_backend(Cubrid))]
#[allow(dead_code)]
struct User {
    id: i32,
    name: String,
}

#[allow(dead_code)]
fn load(conn: &mut CubridConnection) -> QueryResult<Vec<User>> {
    conn.transaction(|conn| users::table.select(User::as_select()).load(conn))
}

fn main() {
    let query = users::table.filter(users::name.eq("Ada")).select(users::id);
    let sql = diesel::debug_query::<Cubrid, _>(&query).to_string();
    let filter = sql.split_once(" WHERE (").unwrap().1;
    println!("{}", filter.split_once(')').unwrap().0);
    // Nothing listens on port 1.
    assert!(CubridConnection::establish("cubrid://dba:@127.0.0.1:1/testdb").is_err());
}
RUST

consumer full "$features" "2026-12-28 10:00:00" <<'RUST'
use diesel::prelude::*;
use diesel::r2d2::{ConnectionManager, Pool};
use diesel_cubrid::{Cubrid, CubridConnection};
use diesel_migrations::MigrationHarness;

diesel::table! {
    events (at) {
        at -> Timestamp,
    }
}

type Events = Vec<chrono::NaiveDateTime>;

#[allow(dead_code)]
fn load(pool: &Pool<ConnectionManager<CubridConnection>>) -> QueryResult<Events> {
    events::table.select(events::at).load(&mut pool.get().unwrap())
}

fn migrates<C: MigrationHarness<Cubrid>>() {}

fn main() {
    migrates::<CubridConnection>();
    let at: chrono::NaiveDateTime = "2026-12-28T10:00:00".parse().unwrap();
    let query = diesel::insert_into(events::table).values(events::at.eq(at));
    let sql = diesel::debug_query::<Cubrid, _>(&query).to_string();
    assert!(sql.starts_with("INSERT INTO `events` (`at`) VALUES (?)"), "{sql}");
    println!("{at}");
}
RUST
echo "Both projects built and ran."
