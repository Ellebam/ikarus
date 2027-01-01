# Scheduled vault history

[Vault history](vault-version-control.md) · [All documentation](README.md)

## Scheduled history

The `ikarus-mainframe` job runs `ikarus mainframe sweep --kind scheduled`. On macOS the job is called `local.vault-commit`. It snapshots notes and updates the recovery bundle. Check the installed service with `ikarus node units --check`. The [job definition](../crates/slop-cellar/src/api.rs) owns the schedule. With the notes [switched off](vault-version-control.md#work-without-notes) the job goes away on Linux and does nothing on macOS. Keep the lock and external repository out of synced folders and the bundle out of the vault.

## When the job stops

`ikarus node units --check` compares only the installed files, so correct files do not prove that the job runs. Run `ikarus doctor` and `ikarus mainframe status`. Check paths, ownership, the last successful commit and the age of the recovery bundle. Retry a busy lease later. Never remove another process's lock or stage another writer's edits. Preserve both sides of any sync conflict. See [recovery](vault-version-control.md#recover-after-loss).
