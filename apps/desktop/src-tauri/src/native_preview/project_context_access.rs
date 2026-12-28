//! Read local, settled public messages only. Avoid the Status path, which
//! inspects installed providers and may reconnect a previously lost process.
use super::*;
use crate::project_context::{fingerprint, source_label, Side, Source, HANDOFF_INVALID, HEADER};

const CHANGED: &str = "会话不可用或归属已改变，请重新选择。";

pub(super) struct Grant {
    project: i64,
    fingerprint: Vec<u8>,
    resource_check: Option<Vec<u8>>,
    issued: Instant,
}

fn display_key(key: &str) -> &str {
    if key == "dsh" {
        "deepseek-harness"
    } else {
        key
    }
}

fn settled(session: &SessionRecord, turn: &TurnRecord) -> bool {
    turn.state == "completed"
        && turn.outcome.as_ref().is_some_and(|outcome| {
            Some(&outcome.session_id) == session.native_session_id.as_ref()
                && !outcome.request_id.is_empty()
                && outcome.request_id == turn.request
                && outcome.business_result == AcpBusinessResult::Text
        })
}

fn fresh<'a>(
    inner: &'a Inner,
    project: i64,
    agent: &str,
    session: &str,
    model: &str,
) -> Result<&'a SessionRecord, String> {
    let mut rows = inner.book.sessions.iter().filter(|row| row.id == session);
    let row = rows.next().ok_or(HANDOFF_INVALID)?;
    if rows.next().is_some()
        || row.project_id != Some(project)
        || display_key(&row.agent) != agent
        || row.model.as_deref() != Some(model)
        || row.lifecycle() != Lifecycle::default()
        || !row.turns.is_empty()
        || row.selection_drift.is_some()
        || inner.store_error.is_some()
        || inner.closed
        || row.native_session_id.as_deref().is_none_or(str::is_empty)
        || inner.book.sessions.iter().any(|s| {
            s.agent == row.agent && s.id != row.id && s.native_session_id == row.native_session_id
        })
    {
        return Err(HANDOFF_INVALID.into());
    }
    Ok(row)
}

impl Host {
    pub(crate) fn append_context_sources(
        &self,
        project: i64,
        choices: &mut Vec<Value>,
    ) -> Result<(), String> {
        let inner = self.inner.try_lock().map_err(|_| CHANGED)?;
        if inner.closed || inner.store_error.is_some() {
            return Err(CHANGED.into());
        }
        for row in inner
            .book
            .sessions
            .iter()
            .rev()
            .filter(|s| s.project_id == Some(project) && !s.lifecycle().archived)
        {
            if PreviewAgent::from_key(&row.agent).is_none() {
                continue;
            }
            for (index, turn) in row.turns.iter().enumerate().rev() {
                if settled(row, turn) {
                    choices.push(json!({
                        "agentId":display_key(&row.agent), "sessionId":row.id,
                        "revision":row.lifecycle().revision,"title":source_label(&row.title), "turn":index+1,
                    }));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn project_source_text(
        &self,
        project: i64,
        source: &Source,
    ) -> Result<String, String> {
        let inner = self.inner.try_lock().map_err(|_| CHANGED)?;
        if inner.closed || inner.store_error.is_some() {
            return Err(CHANGED.into());
        }
        let mut matches = inner
            .book
            .sessions
            .iter()
            .filter(|s| s.id == source.session_id);
        let row = matches.next().ok_or(CHANGED)?;
        if matches.next().is_some()
            || source.turn <= 0
            || row.project_id != Some(project)
            || row.lifecycle().archived
            || i64::try_from(row.lifecycle().revision).ok() != Some(source.revision)
            || PreviewAgent::from_key(&row.agent).is_none()
            || display_key(&row.agent) != source.agent_id
        {
            return Err(CHANGED.into());
        }
        let index = usize::try_from(source.turn - 1).map_err(|_| CHANGED)?;
        let turn = row
            .turns
            .get(index)
            .filter(|t| settled(row, t))
            .ok_or(CHANGED)?;
        Ok(match source.side {
            Side::Human => turn.prompt.clone(),
            Side::Agent => turn.outcome.as_ref().ok_or(CHANGED)?.text.clone(),
        })
    }

    pub(crate) fn revoke_project_context(&self, project: i64) -> Result<(), String> {
        let mut slot = self.context_grant.lock().map_err(|_| HANDOFF_INVALID)?;
        if slot.as_ref().is_some_and(|grant| grant.project == project) {
            *slot = None;
        }
        Ok(())
    }

    pub(crate) fn context_session_count(&self) -> Result<i64, String> {
        let inner = self.inner.try_lock().map_err(|_| HANDOFF_INVALID)?;
        if inner.closed || inner.store_error.is_some() {
            return Err(CHANGED.into());
        }
        i64::try_from(inner.book.sessions.len()).map_err(|_| CHANGED.into())
    }

    pub(crate) fn approve_project_dispatch(
        &self,
        floor: i64,
        project: i64,
        agent: &str,
        session: &str,
        model: &str,
        text: &str,
        resource_check: Option<Vec<u8>>,
    ) -> Result<(), String> {
        let inner = self.inner.try_lock().map_err(|_| HANDOFF_INVALID)?;
        let row = fresh(&inner, project, agent, session, model)?;
        if !inner
            .book
            .sessions
            .iter()
            .skip(usize::try_from(floor).map_err(|_| HANDOFF_INVALID)?)
            .any(|new| new.id == row.id)
        {
            return Err(HANDOFF_INVALID.into());
        }
        let proof = fingerprint(&(agent, session, model, text, &row.native_session_id))
            .map_err(|_| HANDOFF_INVALID)?;
        let mut slot = self.context_grant.lock().map_err(|_| HANDOFF_INVALID)?;
        *slot = Some(Grant {
            project,
            fingerprint: proof,
            resource_check,
            issued: Instant::now(),
        });
        Ok(())
    }

    // Called with the same book lock held through reservation and send.
    pub(super) fn check_context_dispatch(
        &self,
        inner: &Inner,
        agent: PreviewAgent,
        session: &str,
        model: &str,
        text: &str,
    ) -> Result<(), String> {
        if !text.trim().starts_with(HEADER) {
            return Ok(());
        }
        let grant = self
            .context_grant
            .lock()
            .map_err(|_| HANDOFF_INVALID)?
            .take()
            .ok_or(HANDOFF_INVALID)?;
        let key = display_key(agent.key());
        let row = fresh(inner, grant.project, key, session, model)?;
        let proof = fingerprint(&(key, session, model, text, &row.native_session_id))
            .map_err(|_| HANDOFF_INVALID)?;
        if grant.fingerprint != proof || grant.issued.elapsed() > Duration::from_secs(600) {
            return Err(HANDOFF_INVALID.into());
        }
        crate::project_context::recheck_resources(grant.resource_check.as_deref())
            .map_err(|_| HANDOFF_INVALID.into())
    }
}

#[cfg(test)]
impl Host {
    pub(crate) fn isolated_context_book(root: PathBuf) -> Self {
        Self::new(root).with_no_provider(true)
    }

    pub(crate) fn fixture_context_session(&self, project: i64, session: &str) {
        let mut inner = self.inner.lock().unwrap();
        let row: SessionRecord = serde_json::from_value(json!({
            "id":session,"title":"重复标题","agent":"dsh","projectId":project,"cwd":"/synthetic",
            "nativeSessionId":format!("native-{session}"),"model":"model-b","createdAt":1,"turns":[]
        }))
        .unwrap();
        inner.book.sessions.push(row);
    }

    pub(crate) fn fixture_dispatch(
        &self,
        id: &str,
        model: &str,
        message: &str,
    ) -> Result<(), String> {
        let inner = self.inner.lock().unwrap();
        assert!(self.is_no_provider_mode());
        assert!(inner.start_attempts.is_empty());
        self.check_context_dispatch(&inner, PreviewAgent::Dsh, id, model, message)
    }

    pub(crate) fn fixture_move_target(&self, id: &str, project: i64) {
        let mut inner = self.inner.lock().unwrap();
        let target = inner
            .book
            .sessions
            .iter_mut()
            .find(|row| row.id == id)
            .unwrap();
        target.project_id = Some(project);
        target.lifecycle = Some(Lifecycle {
            revision: target.lifecycle().revision + 1,
            archived: false,
        });
    }
}
