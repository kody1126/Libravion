use super::{
    repository::{same, Repository},
    shadow::Snapshot,
    worktree::{bind, publish, Plan},
    Action, Fault, Local, Request,
};
use crate::{engineering, native_preview, project_context, Core, Store};
use serde_json::{json, Value};
use std::sync::{mpsc, Mutex};
use tauri::{Manager, WebviewWindow};

static OPERATION: Mutex<()> = Mutex::new(());

pub(super) fn reference(db: &Store, project: i64) -> Local<String> {
    let _operation = OPERATION.try_lock().map_err(|_| Fault::Busy)?;
    let (bound, repo) = Repository::bound(db, project, None)?;
    let snapshot = Snapshot::capture(&repo)?;
    recheck(db, project, bound.bound_at_ms, &repo)?;
    snapshot.report.reference()
}

fn recheck(db: &Store, project: i64, bound: i64, prior: &Repository) -> Local<Repository> {
    let (_, fresh) = Repository::bound(db, project, Some(bound))?;
    if !same(&prior.root, &fresh.root)?
        || !same(&prior.common, &fresh.common)?
        || !same(&prior.admin, &fresh.admin)?
        || prior.trees != fresh.trees
        || prior.partial != fresh.partial
        || prior.branches != fresh.branches
        || prior.branches_partial != fresh.branches_partial
    {
        return Err(Fault::Stale);
    }
    Ok(fresh)
}

fn confirm(window: &WebviewWindow, prompt: (&'static str, String, &'static str)) -> Local<bool> {
    let (send, recv) = mpsc::sync_channel(1);
    window
        .run_on_main_thread(move || {
            let (title, body, action) = prompt;
            let _ = send.send(crate::mac_desktop::dialog(title, &body, Some(action)));
        })
        .map_err(|_| Fault::Busy)?;
    recv.recv().map_err(|_| Fault::Busy)
}

pub(super) fn handle(window: &WebviewWindow, project: i64, request: Request) -> Local<Value> {
    const MAX_SAFE: i64 = (1 << 53) - 1;
    if !(1..=MAX_SAFE).contains(&project) || !(0..=MAX_SAFE).contains(&request.bound_at_ms) {
        return Err(Fault::Stale);
    }
    let expected = match &request.action {
        Action::Status {} => None,
        Action::Create { snapshot, .. }
        | Action::Switch { snapshot, .. }
        | Action::Diff { snapshot, .. } => Some(snapshot),
    };
    if expected.is_some_and(|stamp| {
        stamp.len() != 64
            || !stamp
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    }) {
        return Err(Fault::Stale);
    }
    let _operation = OPERATION.try_lock().map_err(|_| Fault::Busy)?;
    let core = window.state::<Core>();
    let _updates = core
        .updates
        .begin_agent_operation()
        .map_err(|_| Fault::Busy)?;
    let bound = request.bound_at_ms;
    let db = || core.db().map_err(|_| Fault::Busy);
    let repo = {
        let store = db()?;
        Repository::bound(&store, project, Some(bound))?.1
    };
    let snapshot = Snapshot::capture(&repo)?;
    if let Some(expected) = expected {
        snapshot.report.check(expected)?;
    }
    let (expected, plan) = match request.action {
        Action::Status {} => {
            let store = db()?;
            recheck(&store, project, bound, &repo)?;
            return serde_json::to_value(&snapshot.report).map_err(|_| Fault::Layout);
        }
        Action::Diff {
            snapshot: expected,
            change,
        } => {
            let text = snapshot.diff(&repo, change)?;
            let current = {
                let store = db()?;
                recheck(&store, project, bound, &repo)?
            };
            snapshot.revalidate(&current)?;
            return Ok(json!({"snapshot": expected, "change": change, "patch": text}));
        }
        Action::Create {
            snapshot: expected,
            branch,
        } => (expected, Plan::create(&repo, &branch)?),
        Action::Switch {
            snapshot: expected,
            worktree,
        } => (expected, Plan::switch(&repo, worktree)?),
    };
    snapshot.report.writable()?;
    drop(snapshot);
    if !crate::collect_active_tasks(window.app_handle()).is_empty() {
        return Err(Fault::Busy);
    }
    // Never hold a DB/registry/workbench mutex across a modal interaction.
    if !confirm(window, plan.confirmation(&repo, project)?)? {
        return Ok(json!({"changed": false}));
    }
    let current = {
        let store = db()?;
        recheck(&store, project, bound, &repo)?
    };
    let fresh = Snapshot::capture(&current)?;
    fresh.report.check(&expected)?;
    fresh.report.writable()?;
    let target = match &plan {
        Plan::Switch(tree) => {
            let target = current.target(tree)?;
            let scan = Snapshot::capture(&target)?;
            scan.report.writable()?;
            Some((target, scan))
        }
        Plan::Create { .. } => None,
    };
    // Admission and publication are one serialized operation. Retain all
    // existing UNKNOWN, pending work and updater vetoes on the write path.
    if !crate::collect_active_tasks(window.app_handle()).is_empty() {
        return Err(Fault::Busy);
    }
    let registry = core.registry.try_lock().map_err(|_| Fault::Busy)?;
    if !registry.active_tasks().is_empty() || core.control.requested().map_err(|_| Fault::Busy)? {
        return Err(Fault::Busy);
    }
    let bench = window.state::<engineering::Workbench>();
    let _binding = bench.binding_guard(project).map_err(|_| Fault::Busy)?;
    let mut store = db()?;
    engineering::check_rebind(&store, project).map_err(|_| Fault::Busy)?;
    if store.unsettled_turn_count().map_err(|_| Fault::Busy)? != 0 {
        return Err(Fault::Busy);
    }
    let source = recheck(&store, project, bound, &current)?;
    let created = target.is_none();
    let next = match (target, &plan) {
        (Some((target, scan)), Plan::Switch(tree)) => {
            let fresh_target = source.target(tree)?;
            if !same(&target.root, &fresh_target.root)?
                || !same(&target.admin, &fresh_target.admin)?
            {
                return Err(Fault::Stale);
            }
            fresh.revalidate(&source)?;
            scan.revalidate(&fresh_target)?;
            fresh_target
        }
        (None, Plan::Create { .. }) => publish(&source, &fresh, &plan)?,
        _ => return Err(Fault::Stale),
    };
    let update = project_context::revoke_for_binding(
        &store,
        &window.state::<native_preview::Host>(),
        project,
    )
    .map_err(|_| Fault::Busy)
    .and_then(|_| bind(&mut store, project, bound, &next));
    if created {
        update.map_err(|_| Fault::Partial)?;
    } else {
        update?;
    }
    Ok(json!({"changed": true}))
}
