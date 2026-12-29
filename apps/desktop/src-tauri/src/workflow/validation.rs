use super::model::*;
use crate::{project_context::safe_text, Ipc};
use std::collections::{HashMap, HashSet};

pub(super) fn text(value: &str, max: usize, optional: bool) -> Ipc<()> {
    if optional && value.is_empty() {
        return Ok(());
    }
    if value.trim().is_empty() || value.chars().count() > max {
        return Err(format!("请填写 1 至 {max} 个字符。"));
    }
    safe_text(value, max * 4).map_err(|_| "请移除凭据、内部指令、工具原文或不可见控制字符。".into())
}
fn slug(value: &str, max: usize, dot: bool) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value != "."
        && value != ".."
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-') || dot && b == b'.')
}
fn sha(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn positive_number(id: &str) -> bool {
    !id.starts_with('0')
        && id.bytes().all(|b| b.is_ascii_digit())
        && id
            .parse::<u64>()
            .is_ok_and(|n| n > 0 && n <= 9_007_199_254_740_991)
}

// Only an unescaped, single segment tag. A link records a manual reference,
// not a successful CI conclusion, a signature, or permission to publish.
fn release_tag(tag: &str) -> bool {
    slug(tag, 96, true)
        && tag.as_bytes()[0].is_ascii_alphanumeric()
        && !tag.contains("..")
        && !tag.ends_with('.')
        && !tag.to_ascii_lowercase().ends_with(".lock")
}

pub(super) fn valid_link(value: &str) -> bool {
    if sha(value) {
        return true;
    }
    if let Some(id) = value.strip_prefix("worktree:") {
        return slug(id, 64, false);
    }
    let Some(link) = value.strip_prefix("https://github.com/") else {
        return false;
    };
    if link.len() > 192 {
        return false;
    }
    let parts = link.split('/').collect::<Vec<_>>();
    let [owner, repo, reference @ ..] = parts.as_slice() else {
        return false;
    };
    slug(owner, 39, false)
        && slug(repo, 100, true)
        && match reference {
            ["commit", id] => sha(id),
            ["issues" | "pull", id] | ["actions", "runs", id] => positive_number(id),
            ["releases", "tag", tag] => release_tag(tag),
            _ => false,
        }
}

pub(super) fn links(values: &[String]) -> Ipc<()> {
    let mut found = HashSet::new();
    if values.len() > 8
        || values
            .iter()
            .any(|v| !valid_link(v) || text(v, 224, false).is_err() || !found.insert(v))
    {
        Err("至多 8 条不重复的 GitHub Issue、PR、提交、Actions 运行或 Release 地址、40 位提交号或 worktree:标签。".into())
    } else {
        Ok(())
    }
}

pub(super) fn validate(def: &Definition) -> Ipc<()> {
    structure(def)?;
    super::routing::independent(def, &[])
}

pub(super) fn structure(def: &Definition) -> Ipc<()> {
    text(&def.name, 80, false)?;
    text(&def.goal, 2000, false)?;
    let policy = &def.policy;
    if !(1..=32).contains(&def.nodes.len())
        || !(1..=4).contains(&policy.parallel)
        || !(1..=16).contains(&policy.max_depth)
        || policy.max_retries > 3
        || policy.max_agent_turns > 32
        || !(5..=10080).contains(&policy.ttl_minutes)
    {
        return Err("请检查任务数、并发、重试、时限、深度和轮次上限。".into());
    }
    let mut indices = HashMap::new();
    for (i, n) in def.nodes.iter().enumerate() {
        if !slug(&n.id, 40, false)
            || !n.id.as_bytes()[0].is_ascii_alphabetic()
            || indices.insert(n.id.as_str(), i).is_some()
        {
            return Err("节点编号须以英文字母开头、互不重复且不超过 40 位。".into());
        }
        if n.kind != Kind::Agent && (n.agent.is_some() || n.role.is_some() || n.fallback.is_some())
            || n.fallback.is_some() && n.fallback == n.agent
            || n.priority > 9
            || n.depends_on.len() >= def.nodes.len()
            || n.depends_on.iter().collect::<HashSet<_>>().len() != n.depends_on.len()
        {
            return Err("请检查节点类型、优先级和重复依赖。".into());
        }
        text(&n.title, 80, false)?;
        text(&n.goal, 2000, false)?;
        text(&n.acceptance, 1000, false)?;
        text(&n.context, 4000, true)?;
        if n.kind != Kind::Agent && !n.project_notes.is_empty() {
            return Err("仅 Agent 节点可以传递项目资料。".into());
        }
        crate::project_context::node_inputs::validate(&n.project_notes)?;
        links(&n.links)?;
    }
    // Kahn's algorithm by layers. Graph depth, not input order or number of
    // siblings, consumes the delegation depth limit.
    let mut seen = HashSet::new();
    for _ in 0..policy.max_depth {
        let batch: Vec<_> = def
            .nodes
            .iter()
            .filter(|n| n.depends_on.iter().all(|d| seen.contains(d.as_str())))
            .map(|n| n.id.as_str())
            .collect();
        seen.extend(batch);
        if seen.len() == def.nodes.len() {
            return Ok(());
        }
    }
    Err("存在缺失、循环依赖或依赖深度超过上限。".into())
}

pub(super) fn affordable(def: &Definition) -> bool {
    def.nodes.iter().filter(|n| n.kind == Kind::Agent).count()
        <= usize::from(def.policy.max_agent_turns)
}
