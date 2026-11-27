---
trigger: model_decision
description: When writing or editing database schema, CREATE TABLE statements, or migration logic in src/db/
---

Hard rules for database schema changes in this project:

- **Canonical schemas only.** Table definitions live in the schema constants at the top of
  `src/db/migrations.rs`. Never write a second copy of a table's DDL in a migration — use
  `rebuild_table()`, which copies data automatically. Diverged copies are how fresh installs
  and existing databases drifted apart.
- **Never drop/recreate without full preservation.** `rebuild_table()` re-adds columns the
  canonical schema doesn't know about and copies every shared column. If you write a custom
  migration instead, it must preserve every column — query `PRAGMA table_info`, never
  hardcode a column list for backup/restore.
- **Column count = placeholder count = bind count.** Count them in a test, not by eye.
  sqlx does not check this at compile time with runtime queries.
- **Existing databases are the default case.** CREATE TABLE branches only run for fresh
  installs. A fix that only changes creation SQL does nothing for any real deployment —
  write the migration path and test it against a legacy schema.
- **Never probe constraints by inserting.** Detect schema state via `PRAGMA table_info`,
  `PRAGMA foreign_key_list` and `sqlite_master`. A probe insert that errors for the wrong
  reason silently disables the migration forever (this happened).
- **Migrations must be idempotent and ordered.** They run on every boot. Rebuild triggers
  must be stable: after the rebuild, the trigger condition must be false.
- Verify with `cargo test --test migrations` — both the fresh-database test and the
  legacy-schema tests must pass.
