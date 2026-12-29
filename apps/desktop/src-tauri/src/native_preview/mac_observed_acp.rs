//! Darwin ACP transport ownership, intentionally not a Provider admission.
//!
//! Reuse the existing pre-exec identity barrier and ObserveOnly session.
//! No raw PID/group kill, synthetic pin, same-UID fallback, or Windows Job
//! completeness claim. The production preview gate stays closed. The next
//! admission must bind this transport to the provider's durable ownership and
//! subscription policy, rather than derive permission from its handshake.
use crate::agent_adapter::dsh_acp::{AcpError, AcpTransport, StdioAcpTransport};
use crate::native::darwin_session::{HonestStopVerdict, ObserveOnlySession};
use serde_json::Value;
use std::{fs::File, time::Duration};

/// Evidence of a real Darwin process close; never a complete process tree.
/// A group being empty does not establish that a detached helper exited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StopEvidence {
    pub(super) root_exit_confirmed: bool,
    pub(super) group_empty: Option<bool>,
    pub(super) verdict: HonestStopVerdict,
}
#[allow(dead_code)]
impl StopEvidence {
    /// Personal ACP is a trusted, non-adversarial process-group policy.
    /// Only confirmed group quiescence with no observed residual permits its
    /// local marker release; detached descendants remain unknowable. Never
    /// promote this to Windows Job or Tier1A complete-tree evidence.
    pub(super) fn may_release_personal_marker(self) -> bool {
        self.root_exit_confirmed
            && self.group_empty == Some(true)
            && self.verdict == HonestStopVerdict::PgrpConfirmedResidualsUnknown
    }

    /// The existing Preview Job / updater / reconnect contract needs stronger
    /// proof than Darwin ObserveOnly offers, even on the clean path.
    pub(super) fn may_release_legacy_job(self) -> bool {
        false
    }
}

/// Owns the session and its stdio transport together. The only constructor
/// consumes a previously pinned session and the exact stdio files returned
/// by the pre-exec barrier. No arbitrary path, argv, PID or IPC route here.
///
/// Until each Provider's admission is independently approved, this adapter
/// is exercised only by local synthetic protocol peers. It is not registered
/// as an alternative production launch path.
#[allow(dead_code)]
pub(super) struct MacObservedAcp {
    session: Option<ObserveOnlySession>,
    io: Option<StdioAcpTransport>,
    id: String,
    close_evidence: Option<StopEvidence>,
}
#[allow(dead_code)]
impl MacObservedAcp {
    pub(super) fn attach(
        session: ObserveOnlySession,
        stdin: File,
        stdout: File,
        stderr: File,
    ) -> Self {
        // Live framing validates notification envelopes and prevents private
        // thought text from entering the protocol/UI; this boolean is not
        // the Provider's admission or billing state.
        let io = StdioAcpTransport::attach_observed_pipes(stdin, stdout, stderr, true);
        let id = io.stream_id().to_owned();
        Self { session: Some(session), io: Some(io), id, close_evidence: None }
    }

    fn io(&mut self) -> Result<&mut StdioAcpTransport, AcpError> {
        self.io.as_mut().ok_or_else(|| AcpError::Disconnected("Darwin ACP connection closed".into()))
    }

    pub(super) fn drain_unsolicited_frames(&mut self) -> Result<Vec<Value>, AcpError> {
        self.io()?.drain_unsolicited_frames()
    }

    pub(super) fn is_open(&self) -> bool {
        self.session.is_some() && self.io.is_some()
    }

    pub(super) fn close_evidence(&self) -> Option<StopEvidence> {
        self.close_evidence
    }

    /// Explicit idempotent close. Drop the pipe transport first so its input
    /// writer closes and its bounded reader queue cannot retain the owner.
    /// Only ObserveOnlySession may signal/reap the pinned child. In particular
    /// no raw PID or group lookup is performed after that owner is consumed.
    pub(super) fn close(&mut self) -> Option<StopEvidence> {
        if let Some(mut io) = self.io.take() {
            io.shutdown();
            drop(io);
        }
        if let Some(session) = self.session.take() {
            // We do not claim external stdout/stderr were fully drained: the
            // framing reader can stop on invalid or oversized messages.
            let observed = session.close_and_observe(
                Duration::from_millis(750), Duration::from_secs(2), false,
            );
            self.close_evidence = Some(StopEvidence {
                root_exit_confirmed: observed.exit_confirmed,
                group_empty: observed.pgrp_empty_after_reap,
                verdict: observed.verdict,
            });
        }
        self.close_evidence
    }
}
impl AcpTransport for MacObservedAcp {
    fn stream_id(&self) -> &str { &self.id }
    fn supports_ticks(&self) -> bool { true }
    fn live(&self) -> bool { true }
    fn before_control(&mut self) -> Result<(), AcpError> { self.io()?.before_control() }
    fn submit(&mut self, frame: &Value, check: &mut dyn FnMut() -> Result<(), AcpError>, submitted: &mut bool) -> Result<(), AcpError> {
        self.io()?.submit(frame, check, submitted)
    }
    fn send(&mut self, frame: &Value) -> Result<(), AcpError> { self.io()?.send(frame) }
    fn recv(&mut self, timeout: Duration) -> Result<Value, AcpError> { self.io()?.recv(timeout) }
    fn try_recv(&mut self) -> Result<Option<Value>, AcpError> { self.io()?.try_recv() }
    fn shutdown(&mut self) { let _ = self.close(); }
}
impl Drop for MacObservedAcp {
    fn drop(&mut self) {
        // Bounded explicit close; no fabricated release on Drop.
        let _ = self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    // A REAL child and native macOS session, but no vendor process, account,
    // credentials or network. The echo peer is intentionally not a model.
    #[test]
    fn mac_acp_observed_real_stdio_and_idempotent_close() {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().canonicalize().unwrap();
        let (session, stdin, stdout, stderr) =
            ObserveOnlySession::spawn_interactive(Path::new("/bin/cat"), &[], &[], &cwd).unwrap();
        let pinned = session.pinned();
        assert_eq!(pinned.pid, pinned.pgid);
        assert_ne!(pinned.start, (0, 0));
        let mut pipe = MacObservedAcp::attach(session, stdin, stdout, stderr);
        let id = pipe.stream_id().to_owned();
        let message = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}});
        pipe.send(&message).unwrap();
        assert_eq!(pipe.recv(Duration::from_secs(2)).unwrap(), message);
        let evidence = pipe.close().unwrap();
        assert!(evidence.root_exit_confirmed);
        assert_eq!(evidence.group_empty, Some(true));
        assert_eq!(evidence.verdict, HonestStopVerdict::PgrpConfirmedResidualsUnknown);
        assert!(!evidence.may_release_legacy_job());
        assert!(evidence.may_release_personal_marker());
        assert_eq!(pipe.close(), Some(evidence));
        assert_eq!(pipe.stream_id(), id);
        let mut submitted = false;
        assert!(pipe.submit(&message, &mut || Ok(()), &mut submitted).is_err());
        assert!(!submitted);
    }


    #[test]
    fn mac_acp_observed_root_exit_never_releases_live_group() {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().canonicalize().unwrap();
        // Finite, harmless helper (self-exits). The root exits first. The
        // transport must not kill a group using an unpinned/recycled PID.
        let args = ["-c", r#"/bin/sleep 2 & printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{}}'; exit 0"#];
        let (session, stdin, stdout, stderr) =
            ObserveOnlySession::spawn_interactive(Path::new("/bin/sh"), &args, &[], &cwd).unwrap();
        let mut pipe = MacObservedAcp::attach(session, stdin, stdout, stderr);
        assert_eq!(pipe.recv(Duration::from_secs(1)).unwrap()["id"], 1);
        let evidence = pipe.close().unwrap();
        assert!(evidence.root_exit_confirmed);
        assert_eq!(evidence.verdict, HonestStopVerdict::KnownResidualDetected);
        assert!(!evidence.may_release_legacy_job());
        assert_eq!(pipe.close(), Some(evidence));
        let transport = super::super::PreviewTransport::MacPersonal { inner: Box::new(pipe), filtered: true };
        assert_eq!(transport.mac_personal_exit_confirmed(), Some(false), "root exited but live group must retain personal marker");
        // The fixture's finite child terminates naturally. No PID lookup or
        // signal after the owner is reaped.
        std::thread::sleep(Duration::from_millis(2100));
    }

    #[test]
    fn mac_acp_observed_verdicts_never_release_job() {
        for verdict in [
            HonestStopVerdict::PgrpConfirmedResidualsUnknown,
            HonestStopVerdict::KnownResidualDetected,
            HonestStopVerdict::ExitUncertain,
        ] {
            for group_empty in [Some(true), Some(false), None] {
                for root_exit_confirmed in [true, false] {
                    let evidence = StopEvidence { root_exit_confirmed, group_empty, verdict };
                    assert!(!evidence.may_release_legacy_job());
                    assert_eq!(evidence.may_release_personal_marker(),
                        root_exit_confirmed && group_empty == Some(true)
                        && verdict == HonestStopVerdict::PgrpConfirmedResidualsUnknown);
                }
            }
        }
    }
}
