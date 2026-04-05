#![allow(deprecated)] // ic_cdk 0.19 deprecates many APIs; suppress until upgrade

mod types;
mod state;
mod api;
mod bts;
mod ledger;

use std::io::Read as IoRead;
use std::io::Write as IoWrite;

use crate::state::{with_state, STATE};

#[ic_cdk::pre_upgrade]
fn pre_upgrade() {
    with_state(|state| {
        let bytes = candid::encode_one(state).expect("Failed to encode state");
        let len = bytes.len() as u64;

        // Grow stable memory if needed (pages of 64KiB)
        let pages_needed = ((len + 8 + 65535) / 65536) as u64;
        let current_pages = ic_cdk::api::stable::stable_size();
        if pages_needed > current_pages {
            ic_cdk::api::stable::stable_grow(pages_needed - current_pages)
                .expect("Failed to grow stable memory");
        }

        let mut writer = ic_cdk::stable::StableWriter::default();
        writer.write_all(&len.to_le_bytes()).expect("Failed to write length");
        writer.write_all(&bytes).expect("Failed to write state");
    });
}

#[ic_cdk::post_upgrade]
fn post_upgrade() {
    let mut reader = ic_cdk::stable::StableReader::default();

    let mut len_bytes = [0u8; 8];
    if reader.read_exact(&mut len_bytes).is_err() {
        ic_cdk::println!("Warning: failed to read state length from stable memory, starting fresh");
        return;
    }
    let len = u64::from_le_bytes(len_bytes) as usize;

    if len == 0 {
        return;
    }

    let mut bytes = vec![0u8; len];
    reader.read_exact(&mut bytes).expect("Failed to read state from stable memory");

    let restored: state::State = match candid::decode_one(&bytes) {
        Ok(s) => s,
        Err(e) => {
            // CRITICAL: Do NOT silently start fresh — that would wipe all user data.
            // Trap so the upgrade fails and the previous version is preserved.
            ic_cdk::trap(&format!(
                "CRITICAL: Failed to decode state from stable memory: {}. \
                 Upgrade aborted to prevent data loss. \
                 Fix the deserialization issue before retrying.",
                e
            ));
        }
    };

    STATE.with(|s| {
        *s.borrow_mut() = restored;
    });

    // Re-register timers for in-flight bounties
    let now = ic_cdk::api::time();
    with_state(|state| {
        for (&id, bounty) in &state.bounties {
            match bounty.phase {
                types::BountyPhase::ChallengeWindow { deadline } => {
                    if bounty.challenger.is_none() {
                        let delay = deadline.saturating_sub(now);
                        let bid = id;
                        ic_cdk_timers::set_timer(
                            std::time::Duration::from_nanos(delay),
                            async move { api::auto_finalize_no_challenge(bid); },
                        );
                    }
                }
                types::BountyPhase::EvaluatorAcceptance { deadline } => {
                    let delay = deadline.saturating_sub(now);
                    let bid = id;
                    ic_cdk_timers::set_timer(
                        std::time::Duration::from_nanos(delay),
                        async move { api::check_acceptance_quorum(bid); },
                    );
                }
                types::BountyPhase::BtsEvaluation { deadline } => {
                    let delay = deadline.saturating_sub(now);
                    let bid = id;
                    ic_cdk_timers::set_timer(
                        std::time::Duration::from_nanos(delay),
                        async move { api::auto_settle(bid); },
                    );
                }
                _ => {}
            }
        }
    });
}
