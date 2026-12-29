//! The session's daily appointment: decide, stamp the day, publish one spawn request. pmd never
//! claims or launches it. → `docs/decisions.md`, "pmd publishes a scheduled run as a spawn request".

use anyhow::Result;
use sha2::{Digest, Sha256};

use crate::clock::{Epoch, local_day_index};
use crate::job::AgentLoopState;
use crate::schedule::{self, Due};
use crate::spawn::{self, SpawnArgs, SpawnRequest};
use crate::state::{Config, Tier};

use super::JobScheduler;
use super::session::format_uuid_v4;

impl JobScheduler {
    pub(super) fn keep_appointment(
        &self,
        config: &Config,
        ledger: &mut AgentLoopState,
        now: Epoch,
    ) -> Result<()> {
        let Some(appointment) = &config.schedule else {
            return Ok(());
        };
        // AUTOPILOT OFF MEANS OFF, TESTED AGAINST THIS READ. `daemon::pmd_drives_row` already
        // gated the sweep, but it read the tier EARLIER (`daemon/mod.rs`) than the config this tick
        // re-reads, so a flip in between reached here and published for a Standard row. Measured:
        // `pmtui-codex` drove a tick whose freshly read config said Standard and got one request.
        // The fresher read is the authority, and the day is NOT spent, so re-enabling Autopilot
        // inside the window still keeps the appointment.
        if config.autonomy != Tier::Autopilot {
            return Ok(());
        }
        let due = schedule::due(
            appointment.at_sod,
            ledger.schedule_fired_day,
            now,
            self.utc_offset_secs,
        );
        if due == Due::Idle {
            return Ok(());
        }
        let day = local_day_index(now, self.utc_offset_secs);
        // STAMP BEFORE SENDING: a crash between the two loses ONE firing, while the other order
        // could publish again on every 500 ms sweep.
        ledger.schedule_fired_day = Some(day);
        ledger.updated_at = now;
        self.save_ledger(ledger)?;
        if due == Due::Missed {
            eprintln!(
                "pmd: {} missed its scheduled run; nothing sent",
                self.project_id
            );
            return Ok(());
        }
        let request = SpawnRequest {
            schema_version: spawn::SCHEMA_VERSION,
            request_id: occurrence_id(&self.project_id, day),
            parent_session: self.project_id.clone(),
            created_at: now,
            args: SpawnArgs {
                message: appointment.task.clone(),
                ..SpawnArgs::default()
            }
            .normalized(),
        };
        // Logged, not returned: the day is already spent, so an error would only strike the row
        // toward the poison pause.
        if let Err(error) =
            spawn::publish_request(&spawn::requests_dir(&self.paths.state_dir()), &request)
        {
            eprintln!(
                "pmd: {} could not publish its scheduled run: {error:#}",
                self.project_id
            );
        }
        Ok(())
    }
}

/// The request id of one occurrence, derived so one (session, day) can never name two children.
pub(super) fn occurrence_id(session_id: &str, day: i64) -> String {
    let digest = Sha256::digest(format!("schedule\0{session_id}\0{day}"));
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    format_uuid_v4(bytes)
}
