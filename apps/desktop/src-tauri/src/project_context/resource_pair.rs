//! Synthetic peers assert the actual protocol payload, not just a preview.
use super::*;
use crate::{local_resources::handoff::fixture_resources, store::Edit};
use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

pub(crate) fn exercise_resource_transports(
    registry: crate::native::Registry,
    root: &Path,
) -> Result<()> {
    let node = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join("node"))
        .find(|p| p.is_file())
        .ok_or("missing fixture runtime")?;
    let host = Host::new(root.join("acp")).with_test_peer(
        node,
        fs::canonicalize("tests/native-preview-peer.mjs")?,
        "resource-stream",
    );
    let mut db = Store::open(Path::new(":memory:"))?;
    db.edit(Edit::Project {
        name: "Synthetic".into(),
    })?;
    let synthetic = root.join("synthetic-home");
    let skill_dir = synthetic.join(".codex/skills/sample");
    fs::create_dir_all(&skill_dir)?;
    fs::write(skill_dir.join("SKILL.md"), "---\nname: sample\ndescription: 执行格式核对\nmetadata: not-for-export\n---\nSkill protocol sample")?;
    fs::create_dir_all(synthetic.join(".cursor"))?;
    fs::write(
        synthetic.join(".cursor/mcp.json"),
        r#"{"mcpServers":{
      "docs":{"command":"not-for-export","args":["private-args"],"env":{"TOKEN":"fixture-only"},
      "enabledTools":["read_notes","edit_notes"],"disabledTools":["edit_notes"]},
      "unselected":{"url":"https://example.invalid/private"}
    }}"#,
    )?;
    let (skill, mcp) = fixture_resources(&synthetic, &mut db, 1)?;
    let core = Core {
        control: Default::default(),
        db: Mutex::new(db),
        registry: Arc::new(Mutex::new(registry)),
        cwd: root.join("workspace-v1/runtime"),
        data_root: root.into(),
        updates: crate::updates::test_service(),
    };
    let ctx = |op: Value| -> Result<Value> {
        request(&mut *core.db()?, &host, 1, serde_json::from_value(op)?)
    };
    let approve = |target: Value| -> Result<Value> {
        let p = ctx(json!({"op":"preview","destination":target,"items":[]}))?;
        let receipt = ctx(json!({"op":"confirm","destination":target,"items":[],
            "ticket":p["ticket"],"preview":p["preview"]}))?;
        Ok(json!({"op":"redeem","destination":target,"items":[],
            "ticket":receipt["ticket"],"preview":p["preview"]}))
    };
    let mut a = approve(
        json!({"agentId":"codex","modelId":"a","text":"check the format",
        "resources":[{"item":skill,"portion":"markdown"}]}),
    )?;
    let session = core.db()?.edit(Edit::Session {
        project: Some(1),
        name: "first".into(),
    })?;
    let id = session["session"].as_i64().unwrap();
    a["sessionId"] = json!(id.to_string());
    let message = ctx(a)?;
    core.send_checked(crate::runtime::Request {
        runtime_id: "test".into(),
        catalog_epoch: 0,
        session: id,
        request_id: "00000000-0000-4000-8000-000000000001".into(),
        model: "a".into(),
        effort: Some("high".into()),
        prompt: message["message"].as_str().unwrap().into(),
    })
    .unwrap();
    assert_eq!(core.db()?.snapshot()?["turns"][0]["reply"], "合成回复");

    let acp =
        |v: Value| -> Result<Value> { Ok(host.handle_ipc(serde_json::from_value(v)?, |_| {})?) };
    acp(json!({"op":"connect","agent":"dsh"}))?;
    let config: Value = serde_json::from_str(include_str!("../dsh_native_fixture_config.json"))?;
    let mut b = approve(
        json!({"agentId":"deepseek-harness","modelId":config[0]["currentValue"],
        "text":"review the result","resources":[{"item":mcp,"portion":"declaration"}]}),
    )?;
    let current = acp(json!({"op":"newInProject","agent":"dsh","projectId":1}))?;
    let s = &current["sessions"][0];
    assert_eq!(s["model"], config[0]["currentValue"]);
    b["sessionId"] = s["id"].clone();
    let message = ctx(b)?;
    let mut events = vec![];
    let send = json!({"op":"send","agent":"dsh","id":s["id"],"text":message["message"],
        "request":current["agents"]["dsh"]["next"],"selection":{"model":s["model"],"effort":s["effort"]}});
    let result = host.handle_ipc(serde_json::from_value(send)?, |event| events.push(event))?;
    assert!(result["notSent"].is_null());
    assert!(events.iter().any(|v| v["kind"] == "committed"));
    assert!(serde_json::to_string(&events)?.contains("declaration received"));
    Ok(())
}
