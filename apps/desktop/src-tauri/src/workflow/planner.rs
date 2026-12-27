//! Inspectable, local fallback. It proposes a draft, never an authorization.
//! No prompt is sent to a model to obtain it.
use super::{
    model::*,
    validation::{text, validate},
};
use crate::Result;
use serde_json::{json, Value};

fn task(id: &str, title: &str, kind: Kind, goal: &str, acceptance: &str, parents: &[&str]) -> Spec {
    Spec {
        id: id.into(),
        title: title.into(),
        kind,
        agent: None,
        depends_on: parents.iter().map(|s| s.to_string()).collect(),
        goal: goal.into(),
        context: String::new(),
        acceptance: acceptance.into(),
        priority: 5,
        links: vec![],
    }
}

pub(super) fn propose(goal: String) -> Result<Value> {
    text(&goal, 2000, false)?;
    let lower = goal.to_lowercase();
    let has = |items: &[&str]| items.iter().any(|s| lower.contains(s));
    let engineering = has(&[
        "修复",
        "重构",
        "测试",
        "代码",
        "构建",
        "bug",
        "implement",
        "refactor",
        "commit",
        "pull request",
    ]);
    let research = has(&[
        "研究",
        "资料",
        "调研",
        "检索",
        "来源",
        "research",
        "review literature",
    ]);
    let content = has(&["撰写", "文章", "文案", "编辑", "写作", "publish", "article"]);
    let risky = has(&[
        "发布", "删除", "付款", "支付", "账号", "登录", "推送", "凭据", "账户", "deploy", "push",
        "delete", "release",
    ]);
    let complex = engineering
        || risky
        || goal.chars().count() > 200
        || has(&[
            "然后", "分别", "再由", "并行", "审计", "复验", "分工", "audit", " then ",
        ]);
    let mut nodes = vec![];
    let mut reasons =
        vec!["本机按目标关键词和长度生成可编辑草稿，不读取文件，不访问模型。".to_string()];
    let criterion = if engineering {
        "提供具体改动、对应提交或差异、复现步骤、验证结果及未验证项。"
    } else if research {
        "列出来源、日期、证据与结论的对应关系，标明冲突和未知项。"
    } else if content {
        "给出可交付稿、目标受众和事实核查记录，引用可追溯。"
    } else {
        "给出可核验的结果、证据和仍未解决的限制。"
    };
    if complex {
        nodes.push(task(
            "scope",
            "确认范围与输入",
            Kind::Human,
            "核对目标，提供允许使用的材料、基线、边界和验收条件。",
            "确认任务范围，不在上下文中写入密钥或原始凭据。",
            &[],
        ));
        if engineering {
            nodes.push(task(
                "baseline",
                "记录项目会话概况",
                Kind::Checkpoint,
                "记录本机未归档 Codex 会话与完成轮次计数。",
                "本地工作区读取成功。",
                &["scope"],
            ));
        }
        if risky {
            nodes.push(task(
                "permission",
                "复核操作范围",
                Kind::Approval,
                "请核对外部操作与风险，工具和计费仍需各自单独授权。",
                "明确记录允许与禁止的操作。",
                &["scope"],
            ));
            reasons.push("识别到可能影响外部系统或账户的操作，增加人工复核。".into());
        }
    }
    let parents = nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>();
    let work = task(
        "execute",
        if research {
            "整理依据与结论"
        } else if content {
            "形成初稿"
        } else {
            "执行目标"
        },
        Kind::Agent,
        &goal,
        criterion,
        &parents,
    );
    nodes.push(work);
    if complex {
        nodes.push(task(
            "review",
            "独立核对结果",
            Kind::Human,
            "请由独立复核人核验实际证据，注明身份、发现和整改结果。不可把执行者自测当作独立验收。",
            "记录复核依据、问题和剩余风险。",
            &["execute"],
        ));
        nodes.push(task(
            "accept",
            "最终验收",
            Kind::Approval,
            "根据目标和复核记录决定是否接受结果。",
            criterion,
            &["execute", "review"],
        ));
        reasons.push("多步骤或工程目标保留明确范围、独立复核和人工验收。".into());
    } else {
        reasons.push("目标较短且未识别高风险操作，只建议一项直接执行任务。".into())
    }
    reasons.push(format!("共 {} 个节点，预计至少一轮 Agent 请求，实际费用和耗时未知。请手动指定 Agent，发送前再次核对。",nodes.len()));
    let def = Definition {
        name: goal
            .trim()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(60)
            .collect(),
        goal,
        nodes,
        policy: Policy {
            parallel: 1,
            max_agent_turns: 1,
            max_retries: 0,
            ttl_minutes: 120,
            max_depth: 8,
        },
    };
    validate(&def)?;
    Ok(json!({"definition":def,"reasons":reasons}))
}
