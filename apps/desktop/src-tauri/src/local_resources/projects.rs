//! Project-local preferences. Neither the workspace's free-form resources nor
//! its context, prompts or server configuration are a source of permission.
use super::digest;
use crate::{Result, Store};
use rusqlite::params;
use serde::{Deserialize, Serialize};

const LIMIT: usize = 768;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Binding {
    pub(super) id: String,
    pub(super) revision: String,
    pub(super) server_id: Option<String>,
}

impl Binding {
    fn valid(&self) -> bool {
        digest(&self.id) && digest(&self.revision) && self.server_id.as_deref().is_none_or(digest)
    }
}

pub(super) enum Change {
    Select(Binding),
    Remove(Binding),
}

pub(super) fn apply(
    store: &mut Store,
    project: i64,
    change: Option<Change>,
) -> Result<Vec<Binding>> {
    if !(1..=9_007_199_254_740_991).contains(&project) {
        return Err("project".into());
    }
    store.require_project(project)?;
    let tx = store.0.transaction()?;
    if let Some(change) = change {
        // No upsert. A stale save must not silently replace a different
        // revision, and a stale removal cannot clear a newer selection.
        let (item, sql) = match change {
            Change::Select(item) => (
                item,
                "INSERT INTO project_local_resources(project_id,resource_id,revision,server_id)
                 VALUES (?1,?2,?3,?4)",
            ),
            Change::Remove(item) => (
                item,
                "DELETE FROM project_local_resources WHERE project_id=?1
                 AND resource_id=?2 AND revision=?3 AND server_id=?4",
            ),
        };
        if !item.valid()
            || tx.execute(
                sql,
                params![
                    project,
                    item.id,
                    item.revision,
                    item.server_id.unwrap_or_default()
                ],
            )? != 1
        {
            return Err("changed".into());
        }
    }
    let items = {
        let mut query = tx.prepare(
            "SELECT resource_id,revision,server_id FROM project_local_resources
             WHERE project_id=?1 ORDER BY resource_id,server_id LIMIT ?2",
        )?;
        let rows = query.query_map(params![project, LIMIT + 1], |r| {
            let server: String = r.get(2)?;
            Ok(Binding {
                id: r.get(0)?,
                revision: r.get(1)?,
                server_id: (!server.is_empty()).then_some(server),
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    if items.len() > LIMIT || !items.iter().all(Binding::valid) {
        return Err("inventory".into());
    }
    tx.commit()?;
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Edit;
    use std::path::Path;

    fn mark(id: &str, server: Option<&str>) -> Binding {
        Binding {
            id: id.repeat(64),
            revision: "d".repeat(64),
            server_id: server.map(|value| value.repeat(64)),
        }
    }

    #[test]
    fn project_choices_survive_reopen_with_only_ids_and_never_join_chat_or_context() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let db = dir.path().join("synthetic.sqlite");
        let skill = mark("a", None);
        let mcp = mark("b", Some("e"));
        let other = mark("b", Some("f"));
        {
            let mut store = Store::open(&db)?;
            store.edit(Edit::Project {
                name: "synthetic-one".into(),
            })?;
            store.edit(Edit::Project {
                name: "synthetic-two".into(),
            })?;
            for item in [&skill, &mcp, &other] {
                apply(&mut store, 1, Some(Change::Select(item.clone())))?;
            }
            assert!(apply(&mut store, 2, None)?.is_empty());
            let snapshot = store.edit(Edit::Select {
                project: Some(1),
                session: None,
            })?;
            assert!(!snapshot.to_string().contains(&skill.id));
            for collection in ["resources", "turns"] {
                assert_eq!(snapshot[collection], serde_json::json!([]));
            }
            let records: i64 =
                store
                    .0
                    .query_row("SELECT count(*) FROM project_context_revisions", [], |r| {
                        r.get(0)
                    })?;
            assert_eq!(records, 0);
        }
        let mut store = Store::open(&db)?;
        assert_eq!(
            apply(&mut store, 1, None)?,
            [skill.clone(), mcp.clone(), other.clone()]
        );
        assert!(apply(&mut store, 2, Some(Change::Remove(skill.clone()))).is_err());
        assert_eq!(
            apply(&mut store, 1, Some(Change::Remove(mcp)))?,
            [skill, other]
        );
        Ok(())
    }

    #[test]
    fn stale_or_forged_selections_cannot_overwrite_or_delete_the_current_choice() -> Result<()> {
        let mut store = Store::open(Path::new(":memory:"))?;
        store.edit(Edit::Project {
            name: "synthetic".into(),
        })?;
        let item = mark("a", None);
        for project in [0, -1, 2, i64::MAX] {
            assert!(apply(&mut store, project, Some(Change::Select(item.clone()))).is_err());
        }
        apply(&mut store, 1, Some(Change::Select(item.clone())))?;
        let mut stale = item.clone();
        stale.revision = "b".repeat(64);
        for invalid in [stale, mark("X", None), mark("c", Some("!"))] {
            assert!(apply(&mut store, 1, Some(Change::Select(invalid.clone()))).is_err());
            assert!(apply(&mut store, 1, Some(Change::Remove(invalid))).is_err());
        }
        assert_eq!(apply(&mut store, 1, None)?, [item]);
        Ok(())
    }
}
