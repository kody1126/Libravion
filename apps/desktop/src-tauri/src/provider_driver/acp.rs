use super::*;
use native_preview::Request as Command;

pub(super) struct Acp;
pub(super) struct WindowsDsh;

pub(super) fn needs_admission(command: &Command) -> bool {
    !matches!(command, Command::Status {} | Command::Cancel { .. })
}

// Preserve the original short update hold across the entire native call,
// even if the webview or the awaiting task disappears before it returns.
async fn run(
    app: AppHandle,
    admitted: bool,
    events: Option<Stream>,
    call: impl FnOnce(&AppHandle, Stream) -> Ipc<Value> + Send + 'static,
) -> Reply {
    let events = events.ok_or_else(|| json!(INVALID))?;
    let guard = if admitted {
        Some(app.state::<Core>().updates.begin_agent_operation()?)
    } else {
        None
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        call(&app, events)
    })
    .await
    .map_err(|_| json!("运行状态未知，请核对会话记录"))?
    .map_err(Value::String)
}

pub(super) async fn reconnect_lost(app: AppHandle) -> Reply {
    // The same update service as every other admission, acquired and held
    // on the blocking worker even if the webview drops the response.
    tauri::async_runtime::spawn_blocking(move || {
        let core = app.state::<Core>();
        app.state::<native_preview::Host>()
            .reconnect_lost(&core.updates)
            .map_err(Value::String)
    })
    .await
    .map_err(|_| json!("重连状态未知，请核对连接"))?
}

impl ProviderDriver for Acp {
    type Command = Command;
    async fn execute(app: AppHandle, command: Command, events: Option<Stream>) -> Reply {
        run(
            app,
            needs_admission(&command),
            events,
            move |app, stream| {
                if let Command::SessionLifecycle { agent, id, .. } = &command {
                    let key = if *agent == native_preview::PreviewAgent::Dsh {
                        "deepseek-harness"
                    } else {
                        agent.key()
                    };
                    crate::workflow::session_clear(&app.state::<Core>().db()?.0, key, id)
                        .map_err(|_| "请先核对关联的工作流请求。")?;
                }
                match &command {
                    #[cfg(target_os = "macos")]
                    Command::Connect { agent: native_preview::PreviewAgent::Antigravity } => {
                        crate::mac_environment::antigravity::require_selection(&app.state::<Core>())?;
                    }
                    Command::NewInProject { project_id, .. }
                    | Command::SessionLifecycle {
                        project_id: Some(project_id),
                        ..
                    } => {
                        app.state::<Core>()
                            .db()?
                            .require_project(*project_id)
                            .map_err(|e| e.to_string())?;
                    }
                    _ => {}
                }
                app.state::<native_preview::Host>()
                    .handle_ipc(command, |event| stream.emit(event))
            },
        )
        .await
    }
}

pub(super) async fn send_workflow(
    app: AppHandle,
    command: Command,
    events: Option<Stream>,
    binding: crate::workflow::Binding,
) -> Reply {
    if !matches!(command, Command::Send { .. }) {
        return Err(json!(INVALID));
    }
    run(app, true, events, move |app, stream| {
        let core = app.state::<Core>();
        let host = app.state::<native_preview::Host>();
        let mut gate = crate::workflow::Admission::new(&core, binding);
        let result = host.handle_admitted(command, |event| stream.emit(event), Some(&mut gate));
        let not_sent = result.as_ref().is_ok_and(|v| v.get("notSent").is_some());
        gate.finish(Some(&host), not_sent)
            .map_err(|_| crate::workflow::UNCONFIRMED)?;
        result
    })
    .await
}

impl ProviderDriver for WindowsDsh {
    type Command = dsh_live::Request;
    async fn execute(app: AppHandle, command: Self::Command, events: Option<Stream>) -> Reply {
        let admitted = !matches!(
            &command,
            dsh_live::Request::Status {} | dsh_live::Request::Cancel { .. }
        );
        run(app, admitted, events, move |app, stream| {
            app.state::<dsh_live::Host>()
                .handle(command, |event| stream.emit(event))
        })
        .await
    }
}
