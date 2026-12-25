//! The library's structure as SQL: what `schema.sql` holds and what new
//! libraries are built from.

#[cfg(test)]
use anyhow::Result;
#[cfg(test)]
use rusqlite::Connection;

/// The current library structure, built into the binary.
pub(crate) const SCHEMA: &str = include_str!("schema.sql");

/// Every table, index, trigger and view in the connection, as the SQL that
/// created it, ordered by kind and then name so the same structure always
/// dumps the same way. SQLite's own objects and `schema_migrations` are left
/// out: the migration runner makes and fills that one.
#[cfg(test)]
pub(crate) fn dump(conn: &Connection) -> Result<String> {
    let mut stmt = conn.prepare(
        "SELECT sql FROM sqlite_master
         WHERE sql IS NOT NULL
           AND name NOT LIKE 'sqlite_%'
           AND tbl_name != 'schema_migrations'
         ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1
                            WHEN 'trigger' THEN 2 ELSE 3 END, name",
    )?;
    let statements = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(statements
        .iter()
        .map(|sql| format!("{sql};\n"))
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_database_dumps_the_same_way_twice() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE b (id INTEGER); CREATE TABLE a (id INTEGER);
             CREATE INDEX a_id ON a(id);",
        )
        .unwrap();

        let first = dump(&conn).unwrap();

        assert_eq!(first, dump(&conn).unwrap());
        assert!(first.find("TABLE a").unwrap() < first.find("TABLE b").unwrap());
        assert!(first.find("TABLE b").unwrap() < first.find("INDEX a_id").unwrap());
    }
}

