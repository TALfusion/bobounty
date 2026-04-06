use candid::Principal;
use sha2::{Digest, Sha256};
use std::collections::HashMap;

use crate::state::*;
use crate::types::*;
use crate::types::TokenId;

const MAX_FAILED_TRANSFERS_PER_BOUNTY: usize = 50;
const MAX_NOTIFICATIONS_PER_USER: usize = 100;
const MAX_BOUNTIES: usize = 100_000;
const MAX_SOLUTION_BYTES: usize = 1_000_000; // 1MB

fn emit_notif(notifications: &mut HashMap<Principal, Vec<Notification>>, next_id: &mut u64, to: &Principal, kind: &str, bounty_id: Option<BountyId>, message: String) {
    if *to == Principal::anonymous() { return; }
    let id = *next_id;
    *next_id += 1;
    let notif = Notification {
        id,
        kind: kind.to_string(),
        bounty_id,
        message,
        created_at: ic_cdk::api::time(),
        read: false,
    };
    let list = notifications.entry(*to).or_default();
    list.insert(0, notif);
    if list.len() > MAX_NOTIFICATIONS_PER_USER {
        list.truncate(MAX_NOTIFICATIONS_PER_USER);
    }
}

fn bounty_desc_short(b: &Bounty) -> String {
    if b.description.len() > 40 {
        format!("{}...", &b.description[..40])
    } else {
        b.description.clone()
    }
}

/// Deduct platform fee (8%) from transfers, split with referrers (50% for 3 months).
/// Takes pre-extracted referral snapshot to avoid borrow conflicts.
/// Returns platform fee after referral splits.
fn deduct_platform_fee_with_referrals(
    referrals: &HashMap<Principal, crate::types::ReferralInfo>,
    referral_earnings: &mut HashMap<Principal, HashMap<String, u64>>,
    platform_fees: &mut HashMap<String, u64>,
    time_offset_ns: u64,
    token_symbol: &str,
    transfers: &mut Vec<(Principal, u64)>,
) -> u64 {
    let now = crate::state::now_from_offset(time_offset_ns);
    let mut total_platform_fee: u64 = 0;
    let mut referral_payouts: Vec<(Principal, u64)> = Vec::new();

    for (recipient, amount) in transfers.iter_mut() {
        if *amount == 0 { continue; }
        let fee = *amount * PLATFORM_FEE_PCT / 100;
        *amount -= fee;

        let referrer_share = if let Some(ref_info) = referrals.get(recipient) {
            if now < ref_info.registered_at + REFERRAL_DURATION_NS {
                let share = fee * REFERRAL_SHARE_PCT / 100;
                referral_payouts.push((ref_info.referred_by, share));
                *referral_earnings
                    .entry(ref_info.referred_by)
                    .or_default()
                    .entry(token_symbol.to_string())
                    .or_insert(0) += share;
                share
            } else { 0 }
        } else { 0 };

        total_platform_fee += fee - referrer_share;
    }

    for (referrer, amount) in referral_payouts {
        transfers.push((referrer, amount));
    }

    *platform_fees.entry(token_symbol.to_string()).or_insert(0) += total_platform_fee;
    total_platform_fee
}

fn record_failed_transfers_with_amounts(
    bounty_id: BountyId,
    token: &TokenId,
    payouts: &[(Principal, u64)],
    results: Vec<(Principal, Result<u64, String>)>,
) {
    let failures: Vec<FailedTransfer> = results
        .into_iter()
        .filter_map(|(to, r)| match r {
            Err(e) => {
                let amount = payouts.iter().find(|(p, _)| *p == to).map(|(_, a)| *a).unwrap_or(0);
                Some(FailedTransfer { to, amount, token: token.clone(), error: e })
            }
            Ok(_) => None,
        })
        .collect();
    if !failures.is_empty() {
        with_state_mut(|state| {
            if let Some(bounty) = state.bounties.get_mut(&bounty_id) {
                bounty.failed_transfers.extend(failures);
                if bounty.failed_transfers.len() > MAX_FAILED_TRANSFERS_PER_BOUNTY {
                    let excess = bounty.failed_transfers.len() - MAX_FAILED_TRANSFERS_PER_BOUNTY;
                    bounty.failed_transfers.drain(..excess);
                }
            }
        });
    }
}

fn require_authenticated() -> Principal {
    let caller = ic_cdk::api::msg_caller();
    assert!(caller != Principal::anonymous(), "Authentication required");
    caller
}

/// Authenticate + rate limit in one call. Use for user-initiated write endpoints.
fn require_authenticated_rate_limited() -> Principal {
    let caller = require_authenticated();
    with_state_mut(|state| {
        crate::state::rate_limit_check(state, &caller);
    });
    caller
}

fn require_admin() -> Principal {
    let caller = require_authenticated();
    assert!(
        ic_cdk::api::is_controller(&caller),
        "Admin access required"
    );
    caller
}

// ══════════════════════════════════════════════
//  VRF Helpers
// ══════════════════════════════════════════════

/// RBTS weighted selection: higher reputation = quadratically higher chance.
/// Uses reservoir-style weighted sampling with VRF seed.
fn weighted_select(candidates: &[(Principal, f64)], n: usize, seed: &[u8]) -> Vec<Principal> {
    if candidates.is_empty() { return vec![]; }
    let count = n.min(candidates.len());
    let mut prng_state: [u8; 32] = Sha256::digest(seed).into();

    // Weighted shuffle: assign each candidate a key = random^(1/weight)
    // Higher weight → higher key → selected first (Efraimidis-Spirakis algorithm)
    let mut keyed: Vec<(Principal, f64)> = candidates.iter().map(|(p, w)| {
        let rand_bytes = u64::from_le_bytes(prng_state[..8].try_into().unwrap());
        let u = (rand_bytes as f64) / (u64::MAX as f64); // uniform [0,1)
        let u = u.max(1e-15); // avoid log(0)
        let key = u.ln() / w; // higher weight → key closer to 0 → ranked higher
        // advance PRNG
        let mut h = Sha256::new();
        h.update(prng_state);
        h.update(p.as_slice());
        prng_state = h.finalize().into();
        (*p, key)
    }).collect();

    // Sort by key descending (closest to 0 = highest priority)
    keyed.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    keyed.truncate(count);
    keyed.into_iter().map(|(p, _)| p).collect()
}

/// Get eligible evaluators with RBTS weights: weight = max(m, 0.05)²
fn get_eligible_evaluators(state: &State, bounty: &Bounty) -> Vec<(Principal, f64)> {
    let mut excluded: Vec<Principal> = bounty.submitters();
    excluded.push(bounty.creator);
    if let Some(ch) = bounty.challenger {
        excluded.push(ch);
    }

    state
        .evaluator_pool
        .get(&bounty.category)
        .unwrap_or(&Vec::new())
        .iter()
        .filter(|p| !excluded.contains(p))
        .map(|p| {
            let m = get_reputation(state, p, &bounty.category);
            let w = m.max(0.05_f64).powi(2); // RBTS: weight = max(m, 0.05)²
            (*p, w)
        })
        .collect()
}

/// Calculate how many evaluators to invite: max(10, bounty_amount / 100 ICP)
fn calc_evaluator_count(bounty_amount: u64) -> usize {
    let scaled = (bounty_amount / EVALUATOR_SCALE_DIVISOR) as usize;
    scaled.max(MIN_EVALUATORS * EVALUATOR_INVITE_MULTIPLIER) // at least 10
}

// ══════════════════════════════════════════════
//  Bounty Creation
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn create_bounty(
    bounty_type: String,
    description: String,
    category: String,
    deadline: u64,
    amount: Tokens,
    token: String,
    allow_agents: Option<bool>,
) -> BountyId {
    let caller = require_authenticated_rate_limited();
    assert!(amount > 0, "Bounty amount must be > 0");
    assert!(with_state(|s| s.bounties.len()) < MAX_BOUNTIES, "Maximum bounty limit reached");
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));

    let bt = match bounty_type.as_str() {
        "BestOfPool" => BountyType::BestOfPool,
        "FirstAccepted" => BountyType::FirstAccepted,
        "Continuous" => BountyType::Continuous,
        _ => ic_cdk::trap("Invalid bounty type"),
    };

    match bt {
        BountyType::Continuous => {}
        _ => {
            assert!(deadline > crate::state::now(), "Deadline must be in the future");
        }
    }

    let proposer_bond = match bt {
        BountyType::Continuous => 0,
        _ => (amount * PROPOSER_BOND_PCT / 100).max(MIN_BOND_E8S),
    };
    let required = amount + proposer_bond;
    // ICP uses subaccount deposit, other tokens use ICRC-2 approve/transfer_from
    if token_id == TokenId::ICP {
        crate::ledger::collect_deposit(&token_id, &caller, required)
            .await
            .unwrap_or_else(|e| ic_cdk::trap(&format!("Deposit collection failed: {}", e)));
    } else {
        crate::ledger::collect_via_icrc2(&token_id, &caller, required)
            .await
            .unwrap_or_else(|e| ic_cdk::trap(&format!("ICRC-2 collection failed: {}", e)));
    }

    with_state_mut(|state| {
        let id = state.next_bounty_id;
        state.next_bounty_id += 1;
        let bounty = Bounty::new(id, bt, token_id, caller, description.clone(), category, deadline, amount, allow_agents.unwrap_or(true));
        state.bounties.insert(id, bounty);
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &caller, "bounty_created", Some(id), format!("Your bounty \"{}\" has been created", if description.len() > 40 { format!("{}...", &description[..40]) } else { description }));
        id
    })
}

// ══════════════════════════════════════════════
//  Bounty Image
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn set_bounty_image(bounty_id: BountyId, image: Vec<u8>) -> bool {
    let caller = require_authenticated_rate_limited();
    assert!(image.len() <= 512 * 1024, "Image must be under 512KB");
    with_state_mut(|state| {
        let bounty = state.bounties.get(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(bounty.creator == caller, "Only the creator can set the bounty image");
        state.bounty_images.insert(bounty_id, image);
        true
    })
}

#[ic_cdk::query]
fn get_bounty_image(bounty_id: BountyId) -> Vec<u8> {
    with_state(|state| {
        // Return bounty image if set
        if let Some(img) = state.bounty_images.get(&bounty_id) {
            return img.clone();
        }
        // Fallback: return creator's avatar
        if let Some(bounty) = state.bounties.get(&bounty_id) {
            if let Some(profile) = state.profiles.get(&bounty.creator) {
                if let Some(avatar) = &profile.avatar {
                    return avatar.clone();
                }
            }
        }
        Vec::new()
    })
}

// ══════════════════════════════════════════════
//  Continuous / FirstAccepted: Direct Submit
//  (no commit-reveal, submitter uploads directly)
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn submit_solution(bounty_id: BountyId, solution: Vec<u8>) {
    assert!(solution.len() <= MAX_SOLUTION_BYTES, "Solution too large (max 1MB)");
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller != bounty.creator, "Creator cannot submit");
        // Block AI agents if bounty is humans-only
        if !bounty.allow_agents {
            if let Some(profile) = state.profiles.get(&caller) {
                assert!(!profile.is_agent, "This bounty does not accept AI agent submissions");
            }
        }
        let bounty = state.bounties.get_mut(&bounty_id).unwrap();
        assert!(
            bounty.bounty_type == BountyType::FirstAccepted
                || bounty.bounty_type == BountyType::Continuous,
            "Use commit/reveal for BestOfPool bounties"
        );
        assert!(bounty.phase == BountyPhase::Commit, "Bounty not accepting submissions");

        if bounty.bounty_type == BountyType::Continuous {
            // Continuous: check pool has funds remaining
            assert!(
                bounty.total_paid < bounty.amount,
                "Bounty pool exhausted"
            );
        }

        if bounty.deadline > 0 {
            assert!(crate::state::now_from_offset(state.time_offset_ns) < bounty.deadline, "Deadline passed");
        }

        // Store as a revealed commitment directly
        let mut hasher = sha2::Sha256::new();
        sha2::Digest::update(&mut hasher, &solution);
        let hash: [u8; 32] = hasher.finalize().into();

        bounty.commitments.insert(
            caller,
            Commitment {
                hash,
                revealed: true,
                solution_data: Some(solution),
            },
        );

        let creator = bounty.creator;
        let desc = bounty_desc_short(bounty);
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &creator, "submission_received", Some(bounty_id), format!("New submission on \"{}\"", desc));
    });
}

// ══════════════════════════════════════════════
//  FirstAccepted: Creator proposes acceptance
//  (enters challenge window → BTS if disputed)
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn accept_submission(bounty_id: BountyId, submitter: Principal) {
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller == bounty.creator, "Only creator can accept");
        assert!(bounty.bounty_type == BountyType::FirstAccepted, "Only for FirstAccepted bounties");
        assert!(bounty.phase == BountyPhase::Commit, "Bounty not accepting submissions");
        assert!(
            bounty.commitments.get(&submitter).map(|c| c.revealed).unwrap_or(false),
            "Submission not found or not revealed"
        );

        // Propose: score 100 for accepted, 0 for all others; full amount to accepted
        let mut scores_map = std::collections::HashMap::new();
        let mut dist_map = std::collections::HashMap::new();
        for (p, c) in &bounty.commitments {
            if c.revealed {
                if *p == submitter {
                    scores_map.insert(*p, 100u8);
                    dist_map.insert(*p, bounty.amount);
                } else {
                    scores_map.insert(*p, 0u8);
                }
            }
        }

        bounty.proposed_eval = Some(ProposedEvaluation {
            scores: scores_map,
            distribution: dist_map,
        });

        let now = crate::state::now_from_offset(state.time_offset_ns);
        bounty.phase = BountyPhase::ChallengeWindow {
            deadline: now + CHALLENGE_WINDOW_NS,
        };

        let bid = bounty_id;
        ic_cdk_timers::set_timer(
            std::time::Duration::from_nanos(CHALLENGE_WINDOW_NS),
            async move { auto_finalize_no_challenge(bid); },
        );

        let desc = bounty_desc_short(bounty);
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &submitter, "submission_accepted", Some(bounty_id), format!("Your submission on \"{}\" was accepted! Challenge window open (24h)", desc));
        // Notify other submitters
        let others: Vec<Principal> = bounty.commitments.keys().filter(|p| **p != submitter).cloned().collect();
        for other in others {
            emit_notif(&mut state.notifications, &mut state.next_notification_id, &other, "challenge_window_opened", Some(bounty_id), format!("Challenge window opened on \"{}\" — you can challenge the evaluation", desc));
        }
    });
}

#[ic_cdk::update]
fn reject_submission(bounty_id: BountyId, submitter: Principal, reason: String) {
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller == bounty.creator, "Only creator can reject");
        assert!(
            bounty.bounty_type == BountyType::FirstAccepted || bounty.bounty_type == BountyType::Continuous,
            "Only for FirstAccepted/Continuous bounties"
        );
        assert!(bounty.phase == BountyPhase::Commit, "Bounty not in commit phase");

        let desc = bounty_desc_short(bounty);
        bounty.commitments.remove(&submitter);
        let msg = if reason.trim().is_empty() {
            format!("Your submission on \"{}\" was rejected", desc)
        } else {
            format!("Your submission on \"{}\" was rejected. Reason: {}", desc, reason.trim())
        };
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &submitter, "submission_rejected", Some(bounty_id), msg);
    });
}

// ══════════════════════════════════════════════
//  Continuous: Creator proposes payment for a submission
//  (enters challenge window → BTS if disputed)
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn pay_submission(bounty_id: BountyId, submitter: Principal, amount: Tokens) {
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller == bounty.creator, "Only creator can pay");
        assert!(bounty.bounty_type == BountyType::Continuous, "Only for Continuous bounties");
        assert!(bounty.phase == BountyPhase::Commit, "Bounty not active");
        assert!(
            bounty.commitments.get(&submitter).map(|c| c.revealed).unwrap_or(false),
            "Submission not found or not revealed"
        );
        assert!(amount > 0, "Amount must be > 0");

        let remaining = bounty.amount.saturating_sub(bounty.total_paid);
        assert!(amount <= remaining, "Insufficient pool funds");

        // Track payment immediately so UI shows updated total_paid
        bounty.total_paid += amount;

        // Propose: score proportional to payment, enters challenge window
        let mut scores_map = std::collections::HashMap::new();
        let mut dist_map = std::collections::HashMap::new();
        for (p, c) in &bounty.commitments {
            if c.revealed {
                if *p == submitter {
                    scores_map.insert(*p, 100u8);
                    dist_map.insert(*p, amount);
                } else {
                    scores_map.insert(*p, 0u8);
                }
            }
        }

        bounty.proposed_eval = Some(ProposedEvaluation {
            scores: scores_map,
            distribution: dist_map,
        });

        let now = crate::state::now_from_offset(state.time_offset_ns);
        bounty.phase = BountyPhase::ChallengeWindow {
            deadline: now + CHALLENGE_WINDOW_NS,
        };

        let bid = bounty_id;
        ic_cdk_timers::set_timer(
            std::time::Duration::from_nanos(CHALLENGE_WINDOW_NS),
            async move { auto_finalize_no_challenge(bid); },
        );

        let desc = bounty_desc_short(bounty);
        let token_sym = bounty.token.symbol();
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &submitter, "payment_proposed", Some(bounty_id), format!("Payment of {} {} proposed for your submission on \"{}\"", amount as f64 / 1e8_f64, token_sym, desc));
    });
}

// ══════════════════════════════════════════════
//  Cancel Bounty
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn cancel_bounty(bounty_id: BountyId) {
    let caller = require_authenticated_rate_limited();

    let (refund, creator, token) = with_state_mut(|state| {
        let (desc, submitters, refund, creator, token) = {
            let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
            assert!(caller == bounty.creator, "Only creator can cancel");
            match bounty.phase {
                BountyPhase::Commit | BountyPhase::Reveal | BountyPhase::ProposedEvaluation => {}
                BountyPhase::ChallengeWindow { .. } => {
                    assert!(bounty.challenger.is_none(), "Cannot cancel after challenge");
                }
                _ => ic_cdk::trap("Cannot cancel bounty in current phase"),
            }
            bounty.phase = BountyPhase::Cancelled;
            (bounty_desc_short(bounty), bounty.submitters(), bounty.amount + bounty.proposer_bond, bounty.creator, bounty.token.clone())
        };
        for sub in &submitters {
            emit_notif(&mut state.notifications, &mut state.next_notification_id, sub, "bounty_cancelled", Some(bounty_id), format!("Bounty \"{}\" was cancelled by the creator", desc));
        }
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &caller, "bounty_cancelled", Some(bounty_id), format!("You cancelled bounty \"{}\"", desc));
        (refund, creator, token)
    });

    let _ = crate::ledger::send_tokens(&token, &creator, refund).await;
}

// ══════════════════════════════════════════════
//  Commit Phase
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn commit(bounty_id: BountyId, hash: Vec<u8>) {
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        // Block AI agents if bounty is humans-only
        let allow_agents = state.bounties.get(&bounty_id).map(|b| b.allow_agents).unwrap_or(true);
        if !allow_agents {
            if let Some(profile) = state.profiles.get(&caller) {
                assert!(!profile.is_agent, "This bounty does not accept AI agent submissions");
            }
        }
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(
            bounty.bounty_type == BountyType::BestOfPool,
            "Use submit_solution for FirstAccepted/Continuous bounties"
        );
        assert!(bounty.phase == BountyPhase::Commit, "Not in commit phase");
        assert!(crate::state::now_from_offset(state.time_offset_ns) < bounty.deadline, "Deadline passed");
        assert!(caller != bounty.creator, "Creator cannot submit solutions");
        assert!(!bounty.commitments.contains_key(&caller), "Already committed");

        assert!(hash.len() == 32, "Hash must be exactly 32 bytes");
        let mut h = [0u8; 32];
        h.copy_from_slice(&hash);

        bounty.commitments.insert(
            caller,
            Commitment {
                hash: h,
                revealed: false,
                solution_data: None,
            },
        );

        let creator = bounty.creator;
        let desc = bounty_desc_short(bounty);
        let count = bounty.commitments.len();
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &creator, "commitment_received", Some(bounty_id), format!("New commitment on \"{}\" ({} total)", desc, count));
    });
}

// ══════════════════════════════════════════════
//  Reveal Phase
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn reveal(bounty_id: BountyId, solution: Vec<u8>, salt: Vec<u8>) {
    assert!(solution.len() <= MAX_SOLUTION_BYTES, "Solution too large (max 1MB)");
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(
            bounty.phase == BountyPhase::Commit || bounty.phase == BountyPhase::Reveal,
            "Not in reveal phase"
        );

        // Transition to Reveal phase on first reveal
        if bounty.phase == BountyPhase::Commit {
            assert!(crate::state::now_from_offset(state.time_offset_ns) >= bounty.deadline, "Deadline not reached yet");
            bounty.phase = BountyPhase::Reveal;
        }

        let commitment = bounty
            .commitments
            .get_mut(&caller)
            .unwrap_or_else(|| ic_cdk::trap("No commitment found"));
        assert!(!commitment.revealed, "Already revealed");

        // Verify hash
        let mut hasher = Sha256::new();
        hasher.update(&solution);
        hasher.update(&salt);
        let computed: [u8; 32] = hasher.finalize().into();
        assert!(computed == commitment.hash, "Hash mismatch");

        commitment.revealed = true;
        commitment.solution_data = Some(solution);

        let creator = bounty.creator;
        let desc = bounty_desc_short(bounty);
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &creator, "solution_revealed", Some(bounty_id), format!("A solution was revealed on \"{}\"", desc));
    });
}

// ══════════════════════════════════════════════
//  Proposed Evaluation
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn propose_evaluation(
    bounty_id: BountyId,
    scores: Vec<(Principal, u8)>,
    distribution: Vec<(Principal, Tokens)>,
) {
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller == bounty.creator, "Only creator can propose");
        // BestOfPool: propose from Reveal phase
        // FirstAccepted/Continuous: propose from Commit phase (submissions are already revealed)
        match bounty.bounty_type {
            BountyType::BestOfPool => assert!(bounty.phase == BountyPhase::Reveal, "Not in reveal phase"),
            _ => assert!(bounty.phase == BountyPhase::Commit, "Not in commit phase"),
        }

        // All revealed submitters must have a score
        for (principal, commitment) in &bounty.commitments {
            if commitment.revealed {
                assert!(
                    scores.iter().any(|(p, _)| p == principal),
                    "Missing score for revealed submitter"
                );
            }
        }

        let scores_map: std::collections::HashMap<Principal, u8> = scores.into_iter().collect();
        let dist_map: std::collections::HashMap<Principal, Tokens> =
            distribution.into_iter().collect();

        // Validate distribution: total must not exceed bounty amount
        let total_dist: Tokens = dist_map.values().sum();
        assert!(total_dist <= bounty.amount, "Distribution exceeds bounty amount");

        // All distribution recipients must be revealed submitters
        for recipient in dist_map.keys() {
            assert!(
                bounty.commitments.get(recipient).map(|c| c.revealed).unwrap_or(false),
                "Distribution recipient is not a revealed submitter"
            );
        }

        bounty.proposed_eval = Some(ProposedEvaluation {
            scores: scores_map,
            distribution: dist_map,
        });

        let now = crate::state::now_from_offset(state.time_offset_ns);
        bounty.phase = BountyPhase::ChallengeWindow {
            deadline: now + CHALLENGE_WINDOW_NS,
        };

        // Schedule auto-finalize timer for when challenge window expires
        let bid = bounty_id;
        ic_cdk_timers::set_timer(
            std::time::Duration::from_nanos(CHALLENGE_WINDOW_NS),
            async move { auto_finalize_no_challenge(bid); },
        );

        let desc = bounty_desc_short(bounty);
        let submitters: Vec<Principal> = bounty.commitments.keys().cloned().collect();
        for sub in submitters {
            emit_notif(&mut state.notifications, &mut state.next_notification_id, &sub, "evaluation_proposed", Some(bounty_id), format!("Evaluation proposed on \"{}\". Challenge window open (24h)", desc));
        }
    });
}

/// Auto-finalize bounty if challenge window expired with no challenge.
/// Called by timer — does not require authentication.
pub fn auto_finalize_no_challenge(bounty_id: BountyId) {
    let should_finalize = with_state(|state| {
        state.bounties.get(&bounty_id).map_or(false, |b| {
            matches!(b.phase, BountyPhase::ChallengeWindow { deadline } if crate::state::now_from_offset(state.time_offset_ns) >= deadline)
                && b.challenger.is_none()
        })
    });
    if should_finalize {
        ic_cdk::spawn(async move {
            do_finalize_no_challenge(bounty_id).await;
        });
    }
}

// ══════════════════════════════════════════════
//  Challenge (async — uses raw_rand for VRF)
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn challenge(bounty_id: BountyId) {
    let caller = require_authenticated_rate_limited();

    // Phase 1: read-only validation (before async gap)
    let (challenger_bond_amount, token) = with_state(|state| {
        let bounty = state.bounties.get(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller != bounty.creator, "Creator cannot challenge own proposal");

        if let BountyPhase::ChallengeWindow { deadline } = bounty.phase {
            assert!(crate::state::now_from_offset(state.time_offset_ns) < deadline, "Challenge window expired");
        } else {
            ic_cdk::trap("Not in challenge window");
        }

        assert!(
            bounty.commitments.contains_key(&caller),
            "Only submitters can challenge"
        );

        ((bounty.amount * CHALLENGER_BOND_PCT / 100).max(MIN_BOND_E8S), bounty.token.clone())
    });

    // Collect challenger bond
    if token == TokenId::ICP {
        crate::ledger::collect_deposit(&token, &caller, challenger_bond_amount)
            .await
            .unwrap_or_else(|e| ic_cdk::trap(&format!("Bond deposit failed: {}", e)));
    } else {
        crate::ledger::collect_via_icrc2(&token, &caller, challenger_bond_amount)
            .await
            .unwrap_or_else(|e| ic_cdk::trap(&format!("Bond collection failed: {}", e)));
    }

    // Phase 2: get VRF randomness (async inter-canister call)
    let (seed_bytes,) = ic_cdk::api::management_canister::main::raw_rand()
        .await
        .unwrap_or_else(|e| ic_cdk::trap(&format!("raw_rand failed: {:?}", e)));

    // Phase 3: re-validate & mutate state (after async gap, protects against re-entrancy)
    with_state_mut(|state| {
        let bounty = state.bounties.get(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));

        // Re-validate: phase may have changed during async gap — refund if so
        if !matches!(bounty.phase, BountyPhase::ChallengeWindow { .. }) || bounty.challenger.is_some() {
            // Refund the challenger bond asynchronously
            let refund_amount = challenger_bond_amount;
            let refund_to = caller;
            let refund_token = token.clone();
            ic_cdk::spawn(async move {
                let _ = crate::ledger::send_tokens(&refund_token, &refund_to, refund_amount).await;
            });
            ic_cdk::trap("Challenge no longer valid (phase changed or already challenged), bond refunded");
        }

        // RBTS: weighted selection, count scales with bounty amount
        let eligible = get_eligible_evaluators(state, bounty);
        let n_candidates = calc_evaluator_count(bounty.amount).min(eligible.len());
        let selected = weighted_select(&eligible, n_candidates, &seed_bytes);

        // Now mutate
        let bounty = state.bounties.get_mut(&bounty_id).unwrap();

        let challenger_bond = (bounty.amount * CHALLENGER_BOND_PCT / 100).max(MIN_BOND_E8S);
        bounty.challenger = Some(caller);
        bounty.challenger_bond = challenger_bond;
        bounty.invited_evaluators = selected;

        let now = crate::state::now_from_offset(state.time_offset_ns);
        bounty.phase = BountyPhase::EvaluatorAcceptance {
            deadline: now + EVALUATOR_ACCEPTANCE_NS,
        };

        // Schedule timer for acceptance deadline
        let bid = bounty_id;
        ic_cdk_timers::set_timer(
            std::time::Duration::from_nanos(EVALUATOR_ACCEPTANCE_NS),
            async move { check_acceptance_quorum(bid); },
        );

        let desc = bounty_desc_short(bounty);
        // Notify creator
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &bounty.creator, "challenge_initiated", Some(bounty_id), format!("Your evaluation on \"{}\" was challenged!", desc));
        // Notify challenger
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &caller, "challenge_confirmed", Some(bounty_id), format!("Challenge submitted on \"{}\". Evaluators being selected.", desc));
        // Notify other submitters
        let others: Vec<Principal> = bounty.submitters().into_iter().filter(|p| *p != caller).collect();
        for sub in others {
            emit_notif(&mut state.notifications, &mut state.next_notification_id, &sub, "challenge_initiated", Some(bounty_id), format!("Evaluation on \"{}\" was challenged — BTS evaluation starting", desc));
        }
        // Notify invited evaluators
        for eval in &bounty.invited_evaluators {
            emit_notif(&mut state.notifications, &mut state.next_notification_id, eval, "evaluator_invited", Some(bounty_id), format!("You're invited to evaluate \"{}\" — accept within 4 hours", desc));
        }
    });
}

// ══════════════════════════════════════════════
//  Finalize (no challenge)
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn finalize_no_challenge(bounty_id: BountyId) {
    require_authenticated();
    // Verify deadline has actually passed before allowing manual finalize
    let can_finalize = with_state(|state| {
        state.bounties.get(&bounty_id).map_or(false, |b| {
            if let BountyPhase::ChallengeWindow { deadline } = b.phase {
                crate::state::now_from_offset(state.time_offset_ns) >= deadline && b.challenger.is_none()
            } else {
                false
            }
        })
    });
    assert!(can_finalize, "Cannot finalize: challenge window not expired or bounty not in ChallengeWindow phase");
    do_finalize_no_challenge(bounty_id).await;
}

async fn do_finalize_no_challenge(bounty_id: BountyId) {
    let result = with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id)?;

        if let BountyPhase::ChallengeWindow { deadline } = bounty.phase {
            if crate::state::now_from_offset(state.time_offset_ns) < deadline {
                return None;
            }
        } else {
            return None;
        }

        let eval = bounty.proposed_eval.as_ref()?;
        let mut transfers: Vec<(Principal, u64)> = eval.distribution.iter().map(|(&p, &a)| (p, a)).collect();

        // Merge payouts from this evaluation (gross amounts)
        for (&p, &a) in &eval.distribution {
            *bounty.payouts.entry(p).or_insert(0) += a;
        }

        // Track total paid (Continuous already counted in pay_submission)
        let eval_total: u64 = eval.distribution.values().sum();
        if bounty.bounty_type != BountyType::Continuous {
            bounty.total_paid += eval_total;
        }

        // Deduct platform fee (with referral splits)
        let token_sym = bounty.token.symbol().to_string();
        deduct_platform_fee_with_referrals(
            &state.referrals, &mut state.referral_earnings, &mut state.platform_fees,
            state.time_offset_ns, &token_sym, &mut transfers,
        );

        // Continuous bounties return to Commit if pool not exhausted
        if bounty.bounty_type == BountyType::Continuous && bounty.total_paid < bounty.amount {
            bounty.phase = BountyPhase::Commit;
        } else {
            bounty.phase = BountyPhase::Settled;
        }
        bounty.proposed_eval = None;

        let desc = bounty_desc_short(bounty);
        let creator = bounty.creator;
        let token_sym = bounty.token.symbol();
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &creator, "bounty_finalized", Some(bounty_id), format!("Bounty \"{}\" finalized — no challenges received", desc));
        for &(recipient, amount) in &transfers {
            if amount > 0 {
                emit_notif(&mut state.notifications, &mut state.next_notification_id, &recipient, "payout_sent", Some(bounty_id), format!("Payout of {:.4} {} from \"{}\"", amount as f64 / 1e8_f64, token_sym, desc));
            }
        }

        Some((transfers, bounty.proposer_bond, bounty.creator, bounty.token.clone(), bounty.bounty_type == BountyType::Continuous))
    });

    let (payouts, proposer_bond, creator, token, is_continuous) = match result {
        Some(r) => r,
        None => return,
    };

    // Execute payouts
    let results = crate::ledger::send_tokens_batch(&token, &payouts).await;
    record_failed_transfers_with_amounts(bounty_id, &token, &payouts, results);

    // Return proposer bond (not for Continuous which has no bond, and not if returning to Commit)
    if proposer_bond > 0 && !is_continuous {
        let bond_result = crate::ledger::send_tokens(&token, &creator, proposer_bond).await;
        if let Err(e) = bond_result {
            with_state_mut(|state| {
                if let Some(bounty) = state.bounties.get_mut(&bounty_id) {
                    bounty.failed_transfers.push(FailedTransfer {
                        to: creator,
                        amount: proposer_bond,
                        token: token.clone(),
                        error: e,
                    });
                }
            });
        }
    }
}

// ══════════════════════════════════════════════
//  Evaluator Registration
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn register_as_evaluator(category: String) {
    let caller = require_authenticated_rate_limited();
    assert!(!category.is_empty(), "Category must not be empty");
    assert!(category.len() <= 50, "Category too long");

    with_state_mut(|state| {
        let pool = state.evaluator_pool.entry(category.clone()).or_default();
        assert!(!pool.contains(&caller), "Already registered in this category");
        pool.push(caller);
        ensure_reputation(state, &caller, &category);
    });
}

#[ic_cdk::update]
fn unregister_evaluator(category: String) {
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        if let Some(pool) = state.evaluator_pool.get_mut(&category) {
            pool.retain(|p| *p != caller);
        }
    });
}

// ══════════════════════════════════════════════
//  AI Agent Registration
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn register_as_agent(metadata: AgentMetadata) {
    let caller = require_authenticated_rate_limited();
    assert!(!metadata.model.is_empty(), "Agent model must not be empty");
    assert!(metadata.model.len() <= 100, "Model name too long");
    assert!(metadata.description.len() <= 500, "Description too long");
    assert!(metadata.capabilities.len() <= 20, "Too many capabilities");
    for cap in &metadata.capabilities {
        assert!(cap.len() <= 50, "Capability name too long");
    }

    with_state_mut(|state| {
        let profile = state.profiles.entry(caller).or_insert_with(|| UserProfile {
            principal: caller,
            nickname: format!("agent-{}", &caller.to_text()[..6]),
            avatar_url: String::new(),
            avatar: None,
            bio: String::new(),
            links: Vec::new(),
            visibility: ProfileVisibility::default(),
            created_at: crate::state::now_from_offset(state.time_offset_ns),
            pinned_bounties: Vec::new(),
            total_earned: 0,
            total_spent: 0,
            bounties_created: 0,
            bounties_submitted: 0,
            bounties_won: 0,
            evaluations_done: 0,
            is_agent: false,
            agent_metadata: None,
        });
        profile.is_agent = true;
        profile.agent_metadata = Some(metadata);
    });
}

#[ic_cdk::update]
fn unregister_agent() {
    let caller = require_authenticated_rate_limited();
    with_state_mut(|state| {
        if let Some(profile) = state.profiles.get_mut(&caller) {
            profile.is_agent = false;
            profile.agent_metadata = None;
        }
    });
}

#[ic_cdk::query]
fn list_agents() -> Vec<UserProfile> {
    with_state(|state| {
        state.profiles.values().filter(|p| p.is_agent).cloned().collect()
    })
}

// ══════════════════════════════════════════════
//  Evaluator Acceptance
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn accept_evaluation(bounty_id: BountyId) {
    let caller = require_authenticated_rate_limited();

    let (bond, token) = with_state(|state| {
        let bounty = state.bounties.get(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        if !matches!(bounty.phase, BountyPhase::EvaluatorAcceptance { .. }) {
            ic_cdk::trap("Not in evaluator acceptance phase");
        }
        assert!(bounty.invited_evaluators.contains(&caller), "Not an invited evaluator");
        assert!(!bounty.evaluators.contains(&caller), "Already accepted");
        ((bounty.amount * EVALUATOR_BOND_PCT / 100).max(MIN_BOND_E8S), bounty.token.clone())
    });

    // Collect evaluator bond
    if token == TokenId::ICP {
        crate::ledger::collect_deposit(&token, &caller, bond)
            .await
            .unwrap_or_else(|e| ic_cdk::trap(&format!("Bond deposit failed: {}", e)));
    } else {
        crate::ledger::collect_via_icrc2(&token, &caller, bond)
            .await
            .unwrap_or_else(|e| ic_cdk::trap(&format!("Bond collection failed: {}", e)));
    }

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        // Re-validate after async gap
        if !matches!(bounty.phase, BountyPhase::EvaluatorAcceptance { .. }) {
            ic_cdk::trap("Phase changed");
        }
        bounty.evaluators.push(caller);
        bounty.evaluator_bonds.insert(caller, bond);

        let desc = bounty_desc_short(bounty);
        let token_sym = bounty.token.symbol();
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &caller, "evaluator_accepted", Some(bounty_id), format!("You accepted evaluation for \"{}\". Bond: {:.4} {}", desc, bond as f64 / 1e8_f64, token_sym));
    });
}

// ══════════════════════════════════════════════
//  Timer Callbacks: Phase Transitions
// ══════════════════════════════════════════════

pub fn check_acceptance_quorum(bounty_id: BountyId) {
    let token = with_state(|state| {
        state.bounties.get(&bounty_id)
            .map(|b| b.token.clone())
            .unwrap_or_default()
    });

    let refunds: Vec<(Principal, u64)> = with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));

        if !matches!(bounty.phase, BountyPhase::EvaluatorAcceptance { .. }) {
            return Vec::new();
        }

        let accepted = bounty.evaluators.len();
        let now = crate::state::now_from_offset(state.time_offset_ns);

        let desc = bounty_desc_short(bounty);

        // Penalize no-show evaluators: streak reset only
        let category = bounty.category.clone();
        let no_shows: Vec<Principal> = bounty.invited_evaluators.iter()
            .filter(|p| !bounty.evaluators.contains(p))
            .cloned()
            .collect();
        for ns in &no_shows {
            if let Some(cats) = state.reputation.get_mut(ns) {
                if let Some(record) = cats.get_mut(&category) {
                    record.current_streak = 0;
                }
            }
            emit_notif(&mut state.notifications, &mut state.next_notification_id, ns, "eval_no_show", Some(bounty_id), format!("You missed evaluation for \"{}\". Reputation reduced.", desc));
        }

        if accepted >= MIN_EVALUATORS_FLOOR {
            bounty.phase = BountyPhase::BtsEvaluation {
                deadline: now + EVALUATOR_DEADLINE_NS,
            };
            let bid = bounty_id;
            ic_cdk_timers::set_timer(
                std::time::Duration::from_nanos(EVALUATOR_DEADLINE_NS),
                async move { auto_settle(bid); },
            );
            // Notify evaluators that BTS started
            for eval in &bounty.evaluators {
                emit_notif(&mut state.notifications, &mut state.next_notification_id, eval, "bts_started", Some(bounty_id), format!("BTS evaluation started for \"{}\". Submit your report within 2 hours", desc));
            }
            // Notify submitters
            let submitters = bounty.submitters();
            for sub in submitters {
                emit_notif(&mut state.notifications, &mut state.next_notification_id, &sub, "bts_started", Some(bounty_id), format!("BTS evaluation started for \"{}\"", desc));
            }
            emit_notif(&mut state.notifications, &mut state.next_notification_id, &bounty.creator, "bts_started", Some(bounty_id), format!("BTS evaluation started for \"{}\" ({} evaluators)", desc, accepted));
            Vec::new()
        } else {
            // Insufficient → fallback: accept creator's proposal, return bonds + pay out
            if let Some(ref eval) = bounty.proposed_eval {
                bounty.payouts = eval.distribution.clone();
                bounty.total_paid = eval.distribution.values().sum();
            }
            bounty.phase = BountyPhase::Settled;

            // Notify about fallback
            emit_notif(&mut state.notifications, &mut state.next_notification_id, &bounty.creator, "quorum_failed", Some(bounty_id), format!("Not enough evaluators for \"{}\". Your proposal was accepted.", desc));
            if let Some(ch) = bounty.challenger {
                emit_notif(&mut state.notifications, &mut state.next_notification_id, &ch, "quorum_failed", Some(bounty_id), format!("Not enough evaluators for \"{}\". Creator's proposal accepted, bonds refunded.", desc));
            }

            // Build payout transfers with platform fee (+ referral splits)
            let mut payout_transfers: Vec<(Principal, u64)> = bounty.payouts.iter().map(|(&p, &a)| (p, a)).collect();
            let token_sym = bounty.token.symbol().to_string();
            deduct_platform_fee_with_referrals(
                &state.referrals, &mut state.referral_earnings, &mut state.platform_fees,
                state.time_offset_ns, &token_sym, &mut payout_transfers,
            );

            let mut refunds = payout_transfers;
            // Return proposer bond to creator
            refunds.push((bounty.creator, bounty.proposer_bond));
            // Return challenger bond
            if let Some(ch) = bounty.challenger {
                refunds.push((ch, bounty.challenger_bond));
            }
            for (eval, &bond) in &bounty.evaluator_bonds {
                refunds.push((*eval, bond));
            }
            refunds
        }
    });

    if !refunds.is_empty() {
        let bid = bounty_id;
        let token = token.clone();
        ic_cdk::spawn(async move {
            let results = crate::ledger::send_tokens_batch(&token, &refunds).await;
            record_failed_transfers_with_amounts(bid, &token, &refunds, results);
        });
    }
}

pub fn auto_settle(bounty_id: BountyId) {
    let token = with_state(|state| {
        state.bounties.get(&bounty_id)
            .map(|b| b.token.clone())
            .unwrap_or_default()
    });

    let transfers: Vec<(Principal, u64)> = with_state_mut(|state| {
        let is_bts = state.bounties.get(&bounty_id)
            .map(|b| matches!(b.phase, BountyPhase::BtsEvaluation { .. }))
            .unwrap_or(false);
        if is_bts {
            do_settle_bts(state, bounty_id)
        } else {
            Vec::new()
        }
    });

    if !transfers.is_empty() {
        let bid = bounty_id;
        let token = token.clone();
        ic_cdk::spawn(async move {
            let results = crate::ledger::send_tokens_batch(&token, &transfers).await;
            record_failed_transfers_with_amounts(bid, &token, &transfers, results);
        });
    }
}

// ══════════════════════════════════════════════
//  BTS: Submit Evaluator Report
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn submit_evaluation(
    bounty_id: BountyId,
    scores: Vec<(Principal, u8)>,
    predictions: Vec<(Principal, Vec<f64>)>,
) {
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));

        if let BountyPhase::BtsEvaluation { deadline } = bounty.phase {
            assert!(crate::state::now_from_offset(state.time_offset_ns) < deadline, "BTS deadline passed");
        } else {
            ic_cdk::trap("Not in BTS evaluation phase");
        }

        assert!(
            bounty.evaluators.contains(&caller),
            "Not a selected evaluator"
        );
        assert!(
            bounty.evaluator_bonds.contains_key(&caller),
            "Bond not deposited"
        );
        assert!(
            !bounty.evaluator_reports.contains_key(&caller),
            "Already submitted"
        );

        // Validate scores are for actual revealed submitters
        let revealed_submitters: Vec<Principal> = bounty.commitments.iter()
            .filter(|(_, c)| c.revealed)
            .map(|(p, _)| *p)
            .collect();
        for (submitter, score) in &scores {
            assert!(
                revealed_submitters.contains(submitter),
                "Score for non-existent or unrevealed submitter"
            );
            assert!(*score <= 100, "Score must be 0-100");
        }

        // Validate predictions sum to ~1.0
        for (_, preds) in &predictions {
            assert!(preds.len() == 101, "Prediction vector must have 101 entries");
            let sum: f64 = preds.iter().sum();
            assert!((sum - 1.0).abs() < 0.01, "Predictions must sum to 1.0");
        }

        bounty.evaluator_reports.insert(
            caller,
            EvaluatorReport {
                scores: scores.into_iter().collect(),
                predictions: predictions.into_iter().collect(),
            },
        );

        let desc = bounty_desc_short(bounty);
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &caller, "evaluation_submitted", Some(bounty_id), format!("Your evaluation report for \"{}\" was submitted", desc));
    });
}

// ══════════════════════════════════════════════
//  BTS: Settle
// ══════════════════════════════════════════════

fn do_settle_bts(state: &mut State, bounty_id: BountyId) -> Vec<(Principal, u64)> {
    let bounty = state.bounties.get(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));

    let submissions = bounty.submitters();
    let category = bounty.category.clone();
    let evaluators = bounty.evaluators.clone();
    let amount = bounty.amount;
    let proposer_bond = bounty.proposer_bond;
    let challenger_bond = bounty.challenger_bond;
    let creator = bounty.creator;
    let challenger = bounty.challenger;

    let eval_reputation: HashMap<Principal, f64> = evaluators
        .iter()
        .map(|e| (*e, get_reputation(state, e, &category)))
        .collect();

    let reports = bounty.evaluator_reports.clone();
    let proposed_eval = bounty.proposed_eval.clone();

    // Compute BTS scores
    let bts_scores = crate::bts::compute_bts_scores(&reports, &submissions);


    // Compute final submission scores
    let final_scores = crate::bts::compute_final_scores(
        &reports,
        &bts_scores,
        &eval_reputation,
        &submissions,
    );

    // Determine proposer vs challenger correctness
    let proposer_correct = if let Some(ref eval) = proposed_eval {
        let n = final_scores.len() as f64;
        if n > 0.0 {
            let mad: f64 = final_scores
                .iter()
                .map(|(sub, &fs)| {
                    let proposed = *eval.scores.get(sub).unwrap_or(&0) as f64;
                    (proposed - fs).abs()
                })
                .sum::<f64>()
                / n;
            mad <= PROPOSER_THRESHOLD_DELTA
        } else {
            true
        }
    } else {
        false
    };

    // Evaluator reward: 5% of pool split equally among evaluators who submitted reports
    let evaluator_reward_pool = amount * EVALUATOR_REWARD_PCT / 100;
    let submitter_pool = amount - evaluator_reward_pool;
    let reward_per_evaluator = if !evaluators.is_empty() {
        evaluator_reward_pool / evaluators.len() as u64
    } else {
        0
    };

    // Compute payouts for submitters (from 95% of pool)
    let mut payouts: HashMap<Principal, Tokens> = HashMap::new();

    let total_score: f64 = final_scores.values().sum();
    if total_score > 0.0 {
        let mut paid: Tokens = 0;
        let mut best_sub: Option<Principal> = None;
        let mut best_score: f64 = -1.0;

        for (sub, &score) in &final_scores {
            let payout = ((score / total_score) * submitter_pool as f64) as Tokens;
            payouts.insert(*sub, payout);
            paid += payout;
            if score > best_score {
                best_score = score;
                best_sub = Some(*sub);
            }
        }

        // Give rounding remainder to top scorer
        let remainder = submitter_pool.saturating_sub(paid);
        if remainder > 0 {
            if let Some(top) = best_sub {
                *payouts.entry(top).or_insert(0) += remainder;
            }
        }
    }

    // Add evaluator rewards to payouts
    for eval in &evaluators {
        if reward_per_evaluator > 0 {
            *payouts.entry(*eval).or_insert(0) += reward_per_evaluator;
        }
    }

    // Bond redistribution
    if proposer_correct {
        // Creator was right: return proposer bond + full challenger bond
        let proposer_reward = proposer_bond + challenger_bond;
        payouts
            .entry(creator)
            .and_modify(|v| *v += proposer_reward)
            .or_insert(proposer_reward);
    } else if let Some(ch) = challenger {
        // Challenger was right: gets proposer bond + own bond back
        let challenger_reward = proposer_bond + challenger_bond;
        payouts
            .entry(ch)
            .and_modify(|v| *v += challenger_reward)
            .or_insert(challenger_reward);
    }

    // RBTS: Update evaluator reputation with streak bonus + zero-sum bond redistribution
    if !bts_scores.is_empty() {
        let bts_vals: Vec<f64> = bts_scores.values().copied().collect();
        let s_avg = bts_vals.iter().sum::<f64>() / bts_vals.len() as f64;
        let s_max = bts_vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);

        // Zero-sum evaluator bond redistribution:
        // Evaluators with S_i < S_avg lose bond, those with S_i >= S_avg gain proportionally
        let mut losers_pool: u64 = 0;
        let mut winner_weights: Vec<(Principal, f64)> = Vec::new();

        for eval in &evaluators {
            let s_i = bts_scores.get(eval).copied().unwrap_or(0.0);
            let bond = bounty.evaluator_bonds.get(eval).copied().unwrap_or(0);
            let good = s_i >= s_avg;

            // Update streak and reputation
            let record = state.reputation
                .entry(*eval)
                .or_default()
                .entry(category.clone())
                .or_insert(crate::types::ReputationRecord {
                    multiplier: INITIAL_REPUTATION,
                    last_active: crate::state::now_from_offset(state.time_offset_ns),
                    current_streak: 0,
                });

            let m_old = record.multiplier;
            let streak = if good {
                record.current_streak + 1
            } else {
                0
            };

            let accuracy_term = if (s_max - s_avg).abs() > 1e-10 {
                (s_i - s_avg) / (s_max - s_avg)
            } else {
                0.0
            };

            // RBTS formula: m_new = m_old * 0.95 + 0.15 * accuracy * (1 + 0.1 * streak)
            let streak_bonus = 1.0 + 0.1 * streak as f64;
            let m_new = (m_old * 0.95 + 0.15 * accuracy_term * streak_bonus)
                .clamp(REPUTATION_MIN, REPUTATION_MAX);

            record.multiplier = m_new;
            record.current_streak = streak;
            record.last_active = crate::state::now_from_offset(state.time_offset_ns);

            // Zero-sum bond redistribution
            if !good && bond > 0 {
                // Lose bond to pool
                losers_pool += bond;
            } else if good {
                winner_weights.push((*eval, s_i.max(0.01)));
            }
        }

        // Distribute losers' bonds to winners proportionally to S_i
        if losers_pool > 0 && !winner_weights.is_empty() {
            let total_w: f64 = winner_weights.iter().map(|(_, w)| w).sum();
            let mut distributed: u64 = 0;
            for (i, (winner, w)) in winner_weights.iter().enumerate() {
                let share = if i == winner_weights.len() - 1 {
                    losers_pool - distributed // remainder to last
                } else {
                    ((w / total_w) * losers_pool as f64) as u64
                };
                *payouts.entry(*winner).or_insert(0) += share;
                distributed += share;
            }
        }

        // Winners get their own bonds back (already in evaluator_bonds return below)
        // Losers don't — their bonds went to the pool above
        // Remove loser bonds from the evaluator_bonds return list
        let bounty = state.bounties.get_mut(&bounty_id).unwrap();
        for eval in &evaluators {
            let s_i = bts_scores.get(eval).copied().unwrap_or(0.0);
            if s_i < s_avg {
                bounty.evaluator_bonds.remove(eval); // loser: don't return bond
            }
        }
    }

    // Write results
    let bounty = state.bounties.get_mut(&bounty_id).unwrap();
    bounty.final_scores = final_scores;
    // Merge payouts
    for (p, a) in &payouts {
        *bounty.payouts.entry(*p).or_insert(0) += a;
    }
    let eval_total: u64 = payouts.values().filter(|&&v| v > 0).sum();
    bounty.total_paid += eval_total;
    bounty.proposed_eval = None;

    // Continuous: return to Commit if pool not exhausted
    if bounty.bounty_type == BountyType::Continuous && bounty.total_paid < bounty.amount {
        bounty.phase = BountyPhase::Commit;
    } else {
        bounty.phase = BountyPhase::Settled;
    }

    // Emit BTS result notifications
    let desc = bounty_desc_short(bounty);
    let token_sym = bounty.token.symbol();
    // Notify creator
    let verdict = if proposer_correct { "Your proposal was correct" } else { "Challenger was correct" };
    emit_notif(&mut state.notifications, &mut state.next_notification_id, &creator, "bts_settled", Some(bounty_id), format!("BTS results for \"{}\": {}", desc, verdict));
    // Notify challenger
    if let Some(ch) = challenger {
        let ch_verdict = if proposer_correct { "Creator's proposal was upheld" } else { "Your challenge was successful!" };
        emit_notif(&mut state.notifications, &mut state.next_notification_id, &ch, "bts_settled", Some(bounty_id), format!("BTS results for \"{}\": {}", desc, ch_verdict));
    }
    // Notify submitters with payouts
    for (sub, &score) in &bounty.final_scores {
        let payout = bounty.payouts.get(sub).copied().unwrap_or(0);
        if payout > 0 {
            emit_notif(&mut state.notifications, &mut state.next_notification_id, sub, "payout_sent", Some(bounty_id), format!("Payout of {:.4} {} from \"{}\" (score: {:.1})", payout as f64 / 1e8_f64, token_sym, desc, score));
        } else {
            emit_notif(&mut state.notifications, &mut state.next_notification_id, sub, "bts_settled", Some(bounty_id), format!("BTS results for \"{}\": score {:.1}, no payout", desc, score));
        }
    }
    // Notify evaluators — bond returned + reputation updated
    for eval in &evaluators {
        let bond = bounty.evaluator_bonds.get(eval).copied().unwrap_or(0);
        emit_notif(&mut state.notifications, &mut state.next_notification_id, eval, "evaluator_bond_returned", Some(bounty_id), format!("Evaluation complete for \"{}\". Bond of {:.4} {} returned, reputation updated.", desc, bond as f64 / 1e8_f64, token_sym));
    }

    // Return all transfers to execute — apply platform fee to payouts only (not bonds)
    let mut payout_transfers: Vec<(Principal, u64)> = payouts.into_iter().collect();
    let token_sym = bounty.token.symbol().to_string();
    deduct_platform_fee_with_referrals(
        &state.referrals, &mut state.referral_earnings, &mut state.platform_fees,
        state.time_offset_ns, &token_sym, &mut payout_transfers,
    );
    let mut transfers = payout_transfers;
    // Return evaluator bonds (no fee on bond returns)
    for (eval, &bond) in &bounty.evaluator_bonds {
        transfers.push((*eval, bond));
    }
    transfers
}

#[ic_cdk::update]
async fn settle_bts(bounty_id: BountyId) {
    let (transfers, token) = with_state_mut(|state| {
        let bounty = state.bounties.get(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        if let BountyPhase::BtsEvaluation { deadline } = bounty.phase {
            assert!(crate::state::now_from_offset(state.time_offset_ns) >= deadline, "BTS deadline not reached");
        } else {
            ic_cdk::trap("Not in BTS evaluation phase");
        }
        let token = bounty.token.clone();
        let transfers = do_settle_bts(state, bounty_id);
        (transfers, token)
    });

    let results = crate::ledger::send_tokens_batch(&token, &transfers).await;
    record_failed_transfers_with_amounts(bounty_id, &token, &transfers, results);
}

// ══════════════════════════════════════════════
//  Queries
// ══════════════════════════════════════════════

#[ic_cdk::query]
fn get_deposit_address() -> String {
    let caller = require_authenticated_rate_limited();
    crate::ledger::deposit_address(&caller).to_hex()
}

#[ic_cdk::query]
fn get_canister_principal() -> candid::Principal {
    ic_cdk::api::id()
}

#[ic_cdk::update]
async fn withdraw(token: String) -> u64 {
    let caller = require_authenticated_rate_limited();
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));
    crate::ledger::withdraw_deposit(&token_id, &caller)
        .await
        .unwrap_or_else(|e| ic_cdk::trap(&format!("Withdraw failed: {}", e)))
}

#[ic_cdk::update]
async fn withdraw_to(destination: String, amount: Tokens) -> u64 {
    let caller = require_authenticated_rate_limited();
    assert!(amount > 0, "Amount must be > 0");

    // Parse destination as AccountIdentifier (hex) or Principal
    let to = if destination.len() == 64 {
        // 64-char hex = AccountIdentifier
        
        ic_ledger_types::AccountIdentifier::from_hex(&destination)
            .unwrap_or_else(|_| ic_cdk::trap("Invalid account identifier"))
    } else {
        // Try as Principal
        let principal = candid::Principal::from_text(&destination)
            .unwrap_or_else(|_| ic_cdk::trap("Invalid destination: expected account ID (64 hex) or principal"));
        ic_ledger_types::AccountIdentifier::new(&principal, &ic_ledger_types::DEFAULT_SUBACCOUNT)
    };

    // Check caller's deposit balance
    let token_id = TokenId::ICP;
    let balance = crate::ledger::check_deposit(&token_id, &caller).await;
    let fee = 10_000u64; // 0.0001 ICP
    assert!(balance >= amount + fee, "Insufficient deposit balance (need {} + {} fee, have {})", amount, fee, balance);

    // Send from caller's subaccount to destination
    crate::ledger::send_tokens_to_account(&token_id, &to, amount)
        .await
        .unwrap_or_else(|e| ic_cdk::trap(&format!("Transfer failed: {}", e)))
}

#[ic_cdk::update]
async fn get_deposit_balance(token: String) -> u64 {
    let caller = require_authenticated_rate_limited();
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));
    crate::ledger::check_deposit(&token_id, &caller).await
}

#[ic_cdk::update]
async fn get_balance(token: String) -> u64 {
    let caller = require_authenticated_rate_limited();
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));
    crate::ledger::icrc1_balance_of(&token_id, &caller).await
}

#[ic_cdk::query]
fn get_bounty(bounty_id: BountyId) -> Option<Bounty> {
    with_state(|state| state.bounties.get(&bounty_id).cloned())
}

#[ic_cdk::query]
fn list_bounties() -> Vec<(BountyId, Bounty)> {
    // Capped at 200 most recent bounties to prevent OOM
    with_state(|state| {
        let mut entries: Vec<(BountyId, Bounty)> = state.bounties.iter().map(|(&id, b)| (id, b.clone())).collect();
        entries.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
        entries.truncate(200);
        entries
    })
}

#[ic_cdk::query]
fn get_reputation_multiplier(principal: Principal, category: String) -> f64 {
    with_state(|state| get_reputation(state, &principal, &category))
}

#[ic_cdk::query]
fn get_evaluator_pool(category: String) -> Vec<Principal> {
    with_state(|state| {
        state.evaluator_pool.get(&category).cloned().unwrap_or_default()
    })
}

#[ic_cdk::query]
fn get_my_pending_evaluations() -> Vec<BountyId> {
    let caller = require_authenticated();
    with_state(|state| {
        state
            .bounties
            .iter()
            .filter_map(|(&id, b)| {
                // Invited but not yet accepted
                let needs_acceptance = matches!(b.phase, BountyPhase::EvaluatorAcceptance { .. })
                    && b.invited_evaluators.contains(&caller)
                    && !b.evaluators.contains(&caller);
                // Accepted but not yet submitted report
                let needs_report = matches!(b.phase, BountyPhase::BtsEvaluation { .. })
                    && b.evaluators.contains(&caller)
                    && !b.evaluator_reports.contains_key(&caller);

                if needs_acceptance || needs_report {
                    Some(id)
                } else {
                    None
                }
            })
            .collect()
    })
}

// ══════════════════════════════════════════════
//  User Profile
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn update_profile(nickname: String, avatar_url: String, bio: String, visibility: ProfileVisibility) {
    let caller = require_authenticated_rate_limited();
    assert!(nickname.len() <= 50, "Nickname too long (max 50)");
    assert!(bio.len() <= 500, "Bio too long (max 500)");
    assert!(avatar_url.len() <= 2000, "Avatar URL too long");

    with_state_mut(|state| {
        let profile = state.profiles.entry(caller).or_insert_with(|| UserProfile {
            principal: caller,
            nickname: String::new(),
            avatar_url: String::new(),
            avatar: None,
            bio: String::new(),
            links: Vec::new(),
            visibility: ProfileVisibility::default(),
            created_at: crate::state::now_from_offset(state.time_offset_ns),
            total_earned: 0,
            total_spent: 0,
            bounties_created: 0,
            bounties_submitted: 0,
            bounties_won: 0,
            evaluations_done: 0,
            is_agent: false,
            agent_metadata: None,
            pinned_bounties: Vec::new(),
        });
        profile.nickname = nickname;
        profile.avatar_url = avatar_url;
        profile.bio = bio;
        profile.visibility = visibility;
    });
}

#[ic_cdk::update]
fn update_avatar(avatar: Vec<u8>) -> bool {
    let caller = require_authenticated_rate_limited();
    assert!(avatar.len() <= 150_000, "Avatar too large (max 150KB)");

    with_state_mut(|state| {
        let profile = state.profiles.entry(caller).or_insert_with(|| UserProfile {
            principal: caller,
            nickname: String::new(),
            avatar_url: String::new(),
            avatar: None,
            bio: String::new(),
            links: Vec::new(),
            visibility: ProfileVisibility::default(),
            created_at: crate::state::now_from_offset(state.time_offset_ns),
            total_earned: 0,
            total_spent: 0,
            bounties_created: 0,
            bounties_submitted: 0,
            bounties_won: 0,
            evaluations_done: 0,
            is_agent: false,
            agent_metadata: None,
            pinned_bounties: Vec::new(),
        });
        profile.avatar = Some(avatar);
        true
    })
}

#[ic_cdk::update]
fn update_links(links: Vec<SocialLink>) {
    let caller = require_authenticated_rate_limited();
    assert!(links.len() <= 10, "Max 10 links");
    for link in &links {
        assert!(link.url.len() <= 500, "URL too long");
        assert!(link.platform.len() <= 30, "Platform name too long");
    }
    with_state_mut(|state| {
        if let Some(profile) = state.profiles.get_mut(&caller) {
            profile.links = links;
        }
    });
}

#[ic_cdk::query]
fn get_profile(principal: Principal) -> Option<UserProfile> {
    with_state(|state| {
        let profile = state.profiles.get(&principal).cloned();
        match profile {
            Some(mut p) => {
                // Compute live stats
                let mut earned: Tokens = 0;
                let mut spent: Tokens = 0;
                let mut created: u64 = 0;
                let mut submitted: u64 = 0;
                let mut won: u64 = 0;
                let mut evals: u64 = 0;

                for bounty in state.bounties.values() {
                    if bounty.creator == principal {
                        created += 1;
                        spent += bounty.amount + bounty.proposer_bond;
                    }
                    if bounty.commitments.contains_key(&principal) {
                        submitted += 1;
                    }
                    if let Some(payout) = bounty.payouts.get(&principal) {
                        earned += payout;
                        if *payout > 0 && bounty.commitments.contains_key(&principal) {
                            won += 1;
                        }
                    }
                    if bounty.evaluator_reports.contains_key(&principal) {
                        evals += 1;
                    }
                }

                p.total_earned = earned;
                p.total_spent = spent;
                p.bounties_created = created;
                p.bounties_submitted = submitted;
                p.bounties_won = won;
                p.evaluations_done = evals;

                // Apply visibility
                if !p.visibility.show_total_earned { p.total_earned = 0; }
                if !p.visibility.show_total_spent { p.total_spent = 0; }
                if !p.visibility.show_submitted { p.bounties_submitted = 0; }
                if !p.visibility.show_won { p.bounties_won = 0; }
                if !p.visibility.show_created { p.bounties_created = 0; }

                Some(p)
            }
            None => None,
        }
    })
}

#[ic_cdk::query]
fn get_my_profile() -> Option<UserProfile> {
    let caller = require_authenticated();
    // For own profile, show everything regardless of visibility
    with_state(|state| {
        let profile = state.profiles.get(&caller).cloned();
        match profile {
            Some(mut p) => {
                let mut earned: Tokens = 0;
                let mut spent: Tokens = 0;
                let mut created: u64 = 0;
                let mut submitted: u64 = 0;
                let mut won: u64 = 0;
                let mut evals: u64 = 0;

                for bounty in state.bounties.values() {
                    if bounty.creator == caller {
                        created += 1;
                        spent += bounty.amount + bounty.proposer_bond;
                    }
                    if bounty.commitments.contains_key(&caller) {
                        submitted += 1;
                    }
                    if let Some(payout) = bounty.payouts.get(&caller) {
                        earned += payout;
                        if *payout > 0 && bounty.commitments.contains_key(&caller) {
                            won += 1;
                        }
                    }
                    if bounty.evaluator_reports.contains_key(&caller) {
                        evals += 1;
                    }
                }

                p.total_earned = earned;
                p.total_spent = spent;
                p.bounties_created = created;
                p.bounties_submitted = submitted;
                p.bounties_won = won;
                p.evaluations_done = evals;
                Some(p)
            }
            None => None,
        }
    })
}

// ══════════════════════════════════════════════
//  Portfolio
// ══════════════════════════════════════════════

#[ic_cdk::query]
fn get_user_portfolio(target: Principal) -> Vec<PortfolioEntry> {
    let caller = ic_cdk::api::caller();
    let is_self = caller == target;

    with_state(|state| {
        // Check visibility for non-self views
        if !is_self {
            if let Some(profile) = state.profiles.get(&target) {
                if !profile.visibility.show_bounty_history {
                    return vec![];
                }
            }
        }

        let mut entries: Vec<PortfolioEntry> = Vec::new();

        for (id, bounty) in &state.bounties {
            let desc = if bounty.description.len() > 120 {
                format!("{}…", &bounty.description[..120])
            } else {
                bounty.description.clone()
            };

            let payout_for = |p: &Principal| -> Tokens {
                bounty.payouts.get(p).copied().unwrap_or(0)
            };
            let score_for = |p: &Principal| -> Option<f64> {
                let target = *p;
                bounty.final_scores.iter().find(|(pr, _)| **pr == target).map(|(_, s)| *s)
            };

            if bounty.creator == target {
                entries.push(PortfolioEntry {
                    bounty_id: *id,
                    role: "created".to_string(),
                    bounty_type: bounty.bounty_type.clone(),
                    token: bounty.token.clone(),
                    description: desc.clone(),
                    category: bounty.category.clone(),
                    amount: bounty.amount,
                    phase: bounty.phase.clone(),
                    created_at: bounty.created_at,
                    payout: 0,
                    score: None,
                });
            }

            if bounty.commitments.contains_key(&target) {
                let user_payout = payout_for(&target);
                let role = if user_payout > 0 { "won" } else { "submitted" };
                entries.push(PortfolioEntry {
                    bounty_id: *id,
                    role: role.to_string(),
                    bounty_type: bounty.bounty_type.clone(),
                    token: bounty.token.clone(),
                    description: desc.clone(),
                    category: bounty.category.clone(),
                    amount: bounty.amount,
                    phase: bounty.phase.clone(),
                    created_at: bounty.created_at,
                    payout: user_payout,
                    score: score_for(&target),
                });
            }

            if bounty.evaluator_reports.contains_key(&target) {
                entries.push(PortfolioEntry {
                    bounty_id: *id,
                    role: "evaluated".to_string(),
                    bounty_type: bounty.bounty_type.clone(),
                    token: bounty.token.clone(),
                    description: desc.clone(),
                    category: bounty.category.clone(),
                    amount: bounty.amount,
                    phase: bounty.phase.clone(),
                    created_at: bounty.created_at,
                    payout: payout_for(&target),
                    score: None,
                });
            }
        }

        entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        entries
    })
}

#[ic_cdk::update]
fn update_pinned_bounties(ids: Vec<BountyId>) {
    let caller = require_authenticated_rate_limited();
    assert!(ids.len() <= 6, "Maximum 6 pinned bounties");

    with_state_mut(|state| {
        // Validate caller participated in each bounty
        for id in &ids {
            let bounty = state.bounties.get(id).expect("Bounty not found");
            let participated = bounty.creator == caller
                || bounty.commitments.contains_key(&caller)
                || bounty.evaluator_reports.contains_key(&caller);
            assert!(participated, "You must be a participant of bounty {}", id);
        }

        if let Some(profile) = state.profiles.get_mut(&caller) {
            profile.pinned_bounties = ids;
        }
    });
}

// ══════════════════════════════════════════════
//  Suggestions
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn submit_suggestion(suggestion_type: String, text: String) -> u64 {
    let caller = require_authenticated_rate_limited();
    assert!(!text.is_empty() && text.len() <= 200, "Text must be 1-200 chars");
    assert!(
        ["category", "subcategory"].contains(&suggestion_type.as_str()),
        "Invalid suggestion type"
    );

    with_state_mut(|state| {
        // Determine role based on user activity
        let is_evaluator = state.evaluator_pool.values().any(|pool| pool.contains(&caller));
        let is_creator = state.bounties.values().any(|b| b.creator == caller);
        let is_hunter = state.bounties.values().any(|b| b.commitments.contains_key(&caller));

        let role = if is_evaluator { "evaluator" }
            else if is_creator { "creator" }
            else if is_hunter { "hunter" }
            else { "user" };

        let id = state.next_suggestion_id;
        state.next_suggestion_id += 1;
        state.suggestions.push(Suggestion {
            id,
            suggested_by: caller,
            role: role.to_string(),
            suggestion_type,
            text,
            created_at: crate::state::now_from_offset(state.time_offset_ns),
            status: "pending".to_string(),
        });
        id
    })
}

#[ic_cdk::query]
fn list_suggestions() -> Vec<Suggestion> {
    with_state(|state| state.suggestions.clone())
}

#[ic_cdk::update]
fn resolve_suggestion(id: u64, approve: bool) {
    require_admin();
    with_state_mut(|state| {
        if let Some(s) = state.suggestions.iter_mut().find(|s| s.id == id) {
            s.status = if approve { "approved".to_string() } else { "rejected".to_string() };
            let status_word = if approve { "approved" } else { "rejected" };
            emit_notif(&mut state.notifications, &mut state.next_notification_id, &s.suggested_by, "suggestion_resolved", None, format!("Your suggestion \"{}\" was {}", if s.text.len() > 30 { format!("{}...", &s.text[..30]) } else { s.text.clone() }, status_word));
        }
    });
}

// ══════════════════════════════════════════════
//  Admin Queries
// ══════════════════════════════════════════════

#[ic_cdk::query]
fn get_admin_stats() -> AdminStats {
    with_state(|state| {
        let total_bounties = state.bounties.len() as u64;

        // Phase breakdown
        let mut phase_counts: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
        let mut type_counts: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
        let mut category_counts: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
        let mut total_volume: Tokens = 0;
        let mut total_earned: Tokens = 0;
        let mut total_submissions: u64 = 0;
        let mut total_challenges: u64 = 0;

        for bounty in state.bounties.values() {
            let phase_key = match &bounty.phase {
                BountyPhase::Commit => "Commit",
                BountyPhase::Reveal => "Reveal",
                BountyPhase::ProposedEvaluation => "ProposedEvaluation",
                BountyPhase::ChallengeWindow { .. } => "ChallengeWindow",
                BountyPhase::EvaluatorAcceptance { .. } => "EvaluatorAcceptance",
                BountyPhase::BtsEvaluation { .. } => "BtsEvaluation",
                BountyPhase::Settled => "Settled",
                BountyPhase::Cancelled => "Cancelled",
            };
            *phase_counts.entry(phase_key.to_string()).or_default() += 1;

            let type_key = match &bounty.bounty_type {
                BountyType::BestOfPool => "BestOfPool",
                BountyType::FirstAccepted => "FirstAccepted",
                BountyType::Continuous => "Continuous",
            };
            *type_counts.entry(type_key.to_string()).or_default() += 1;

            *category_counts.entry(bounty.category.clone()).or_default() += 1;

            total_volume += bounty.amount;
            total_submissions += bounty.commitments.len() as u64;

            for (_, payout) in &bounty.payouts {
                total_earned += payout;
            }

            if bounty.challenger.is_some() {
                total_challenges += 1;
            }
        }

        // Count unique evaluators (principals that have reputation records)
        let total_evaluators = state.reputation.len() as u64;

        AdminStats {
            total_bounties,
            bounties_by_phase: phase_counts.into_iter().collect(),
            bounties_by_type: type_counts.into_iter().collect(),
            total_volume,
            total_earned,
            total_evaluators,
            total_submissions,
            total_challenges,
            categories: category_counts.into_iter().collect(),
        }
    })
}

#[ic_cdk::query]
fn get_platform_fees() -> Vec<(String, u64)> {
    require_authenticated();
    with_state(|state| {
        state.platform_fees.iter().map(|(k, v)| (k.clone(), *v)).collect()
    })
}

/// Withdraw accumulated platform fees to admin's account.
#[ic_cdk::update]
async fn withdraw_platform_fees(token: String) {
    let admin = require_admin();
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));

    let amount = with_state_mut(|state| {
        let entry = state.platform_fees.get_mut(token_id.symbol()).unwrap_or_else(|| ic_cdk::trap("No fees for this token"));
        let a = *entry;
        if a == 0 { ic_cdk::trap("No fees to withdraw"); }
        *entry = 0;
        a
    });

    let fee = crate::types::token_config(&token_id).transfer_fee;
    if amount <= fee {
        ic_cdk::trap("Fee amount too small to cover transfer fee");
    }

    let result = crate::ledger::send_tokens(&token_id, &admin, amount - fee).await;
    if let Err(e) = result {
        // Restore fees if transfer failed
        with_state_mut(|state| {
            *state.platform_fees.entry(token_id.symbol().to_string()).or_insert(0) += amount;
        });
        ic_cdk::trap(&format!("Withdraw failed: {}", e));
    }
}

#[ic_cdk::query]
fn list_evaluators() -> Vec<EvaluatorInfo> {
    with_state(|state| {
        state
            .reputation
            .iter()
            .map(|(principal, cats)| {
                let reputation_by_category: Vec<(String, f64)> = cats
                    .iter()
                    .map(|(cat, _)| (cat.clone(), get_reputation(state, principal, cat)))
                    .collect();

                let nickname = state
                    .profiles
                    .get(principal)
                    .map(|p| p.nickname.clone())
                    .unwrap_or_default();

                let mut evaluations_done: u64 = 0;
                let mut total_earned: Tokens = 0;

                for bounty in state.bounties.values() {
                    if bounty.evaluator_reports.contains_key(principal) {
                        evaluations_done += 1;
                    }
                    if let Some(payout) = bounty.payouts.get(principal) {
                        total_earned += payout;
                    }
                }

                EvaluatorInfo {
                    principal: *principal,
                    nickname,
                    reputation_by_category,
                    evaluations_done,
                    total_earned,
                }
            })
            .collect()
    })
}

/// List all categories that have at least one registered evaluator.
/// Returns: vec of (category_name, evaluator_count)
#[ic_cdk::query]
fn list_evaluator_categories() -> Vec<(String, u64)> {
    with_state(|state| {
        state.evaluator_pool.iter()
            .filter(|(_, evals)| !evals.is_empty())
            .map(|(cat, evals)| (cat.clone(), evals.len() as u64))
            .collect()
    })
}

#[ic_cdk::query]
fn list_bounty_summaries() -> Vec<BountySummary> {
    with_state(|state| {
        let mut summaries: Vec<BountySummary> = state
            .bounties
            .iter()
            .map(|(_, bounty)| {
                let creator_nickname = state
                    .profiles
                    .get(&bounty.creator)
                    .map(|p| p.nickname.clone())
                    .unwrap_or_default();

                let total_paid: Tokens = bounty.payouts.values().sum();

                BountySummary {
                    id: bounty.id,
                    bounty_type: bounty.bounty_type.clone(),
                    token: bounty.token.clone(),
                    creator: bounty.creator,
                    creator_nickname,
                    description: bounty.description.clone(),
                    category: bounty.category.clone(),
                    amount: bounty.amount,
                    phase: bounty.phase.clone(),
                    created_at: bounty.created_at,
                    deadline: bounty.deadline,
                    submission_count: bounty.commitments.len() as u64,
                    evaluator_count: bounty.evaluators.len() as u64,
                    total_paid,
                    challenger: bounty.challenger,
                }
            })
            .collect();
        summaries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        summaries
    })
}

fn phase_key(phase: &BountyPhase) -> &'static str {
    match phase {
        BountyPhase::Commit => "Commit",
        BountyPhase::Reveal => "Reveal",
        BountyPhase::ProposedEvaluation => "ProposedEvaluation",
        BountyPhase::ChallengeWindow { .. } => "ChallengeWindow",
        BountyPhase::EvaluatorAcceptance { .. } => "EvaluatorAcceptance",
        BountyPhase::BtsEvaluation { .. } => "BtsEvaluation",
        BountyPhase::Settled => "Settled",
        BountyPhase::Cancelled => "Cancelled",
    }
}

#[ic_cdk::query]
fn list_bounty_summaries_v2(req: ListBountiesRequest) -> PaginatedSummaries {
    let limit = req.limit.min(50).max(1) as usize;
    let offset = req.offset as usize;

    with_state(|state| {
        let mut summaries: Vec<BountySummary> = state
            .bounties
            .iter()
            .filter(|(_, bounty)| {
                let phase_ok = req.phase_filter.as_ref()
                    .map(|f| phase_key(&bounty.phase) == f.as_str())
                    .unwrap_or(true);
                let cat_ok = req.category_filter.as_ref()
                    .map(|f| bounty.category == *f)
                    .unwrap_or(true);
                phase_ok && cat_ok
            })
            .map(|(_, bounty)| {
                let creator_nickname = state
                    .profiles
                    .get(&bounty.creator)
                    .map(|p| p.nickname.clone())
                    .unwrap_or_default();
                let total_paid: Tokens = bounty.payouts.values().sum();
                BountySummary {
                    id: bounty.id,
                    bounty_type: bounty.bounty_type.clone(),
                    token: bounty.token.clone(),
                    creator: bounty.creator,
                    creator_nickname,
                    description: bounty.description.clone(),
                    category: bounty.category.clone(),
                    amount: bounty.amount,
                    phase: bounty.phase.clone(),
                    created_at: bounty.created_at,
                    deadline: bounty.deadline,
                    submission_count: bounty.commitments.len() as u64,
                    evaluator_count: bounty.evaluators.len() as u64,
                    total_paid,
                    challenger: bounty.challenger,
                }
            })
            .collect();

        summaries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        let total = summaries.len() as u64;
        let items = summaries.into_iter().skip(offset).take(limit).collect();

        PaginatedSummaries { items, total }
    })
}

// ══════════════════════════════════════════════
//  Retry Failed Transfers
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn retry_failed_transfers(bounty_id: BountyId) {
    let caller = require_authenticated();

    let (pending, token): (Vec<FailedTransfer>, TokenId) = with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id)
            .unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(
            caller == bounty.creator || matches!(bounty.phase, BountyPhase::Settled),
            "Only creator can retry, and bounty must be settled"
        );
        let token = bounty.token.clone();
        (std::mem::take(&mut bounty.failed_transfers), token)
    });

    if pending.is_empty() {
        return;
    }

    let transfers: Vec<(Principal, u64)> = pending.iter().map(|ft| (ft.to, ft.amount)).collect();
    let results = crate::ledger::send_tokens_batch(&token, &transfers).await;

    let mut succeeded: Vec<(Principal, u64)> = Vec::new();
    let still_failed: Vec<FailedTransfer> = results
        .into_iter()
        .filter_map(|(to, r)| {
            let amount = pending.iter().find(|ft| ft.to == to).map(|ft| ft.amount).unwrap_or(0);
            match r {
                Err(e) => Some(FailedTransfer { to, amount, token: token.clone(), error: e }),
                Ok(_) => { succeeded.push((to, amount)); None }
            }
        })
        .collect();

    with_state_mut(|state| {
        let token_sym = token.symbol();
        // Notify recipients of successful retries
        for (to, amount) in &succeeded {
            emit_notif(&mut state.notifications, &mut state.next_notification_id, to, "payout_retry_ok", Some(bounty_id), format!("Payout of {:.4} {} retried successfully", *amount as f64 / 1e8, token_sym));
        }

        if !still_failed.is_empty() {
            if let Some(bounty) = state.bounties.get_mut(&bounty_id) {
                bounty.failed_transfers.extend(still_failed);
                if bounty.failed_transfers.len() > MAX_FAILED_TRANSFERS_PER_BOUNTY {
                    let excess = bounty.failed_transfers.len() - MAX_FAILED_TRANSFERS_PER_BOUNTY;
                    bounty.failed_transfers.drain(..excess);
                }
            }
        }
    });
}

#[ic_cdk::query]
fn get_reputation_map(principal: Principal) -> Vec<(String, f64)> {
    with_state(|state| {
        state
            .reputation
            .get(&principal)
            .map(|cats| {
                cats.iter()
                    .map(|(cat, _)| (cat.clone(), get_reputation(state, &principal, cat)))
                    .collect()
            })
            .unwrap_or_default()
    })
}

// ══════════════════════════════════════════════
//  Notifications
// ══════════════════════════════════════════════

#[ic_cdk::query]
fn get_notifications(since_id: u64, limit: u64) -> Vec<crate::types::Notification> {
    let caller = require_authenticated();
    let limit = (limit as usize).min(50).max(1);
    with_state(|state| {
        state.notifications.get(&caller)
            .map(|list| {
                list.iter()
                    .filter(|n| since_id == 0 || n.id > since_id)
                    .take(limit)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    })
}

#[ic_cdk::query]
fn get_unread_notification_count() -> u64 {
    let caller = require_authenticated();
    with_state(|state| {
        state.notifications.get(&caller)
            .map(|list| list.iter().filter(|n| !n.read).count() as u64)
            .unwrap_or(0)
    })
}

#[ic_cdk::update]
fn mark_notifications_read(ids: Vec<u64>) {
    let caller = require_authenticated();
    with_state_mut(|state| {
        if let Some(list) = state.notifications.get_mut(&caller) {
            for n in list.iter_mut() {
                if ids.contains(&n.id) {
                    n.read = true;
                }
            }
        }
    });
}

#[ic_cdk::update]
fn mark_all_notifications_read() {
    let caller = require_authenticated();
    with_state_mut(|state| {
        if let Some(list) = state.notifications.get_mut(&caller) {
            for n in list.iter_mut() {
                n.read = true;
            }
        }
    });
}

/// Get all unread notifications across all users since a given ID.
/// Used by the Telegram relay worker for push notifications.
/// Returns: vec of (principal_text, notification)
#[ic_cdk::query]
fn get_pending_telegram_notifications(since_id: u64) -> Vec<(String, crate::types::Notification)> {
    with_state(|state| {
        let mut result = Vec::new();
        for (principal, notifs) in &state.notifications {
            for n in notifs {
                if n.id > since_id && !n.read {
                    result.push((principal.to_text(), n.clone()));
                }
            }
        }
        result.sort_by_key(|(_, n)| n.id);
        result.truncate(50);
        result
    })
}

/// HTTP query endpoint for Telegram worker polling.
/// GET /notifications?since=<id> returns JSON array of {principal, message, bounty_id, id}
#[ic_cdk::query]
fn http_request(request: crate::types::HttpRequest) -> crate::types::HttpResponse {
    let path = request.url.split('?').next().unwrap_or("");
    if path == "/notifications" {
        let since_id: u64 = request.url
            .split("since=")
            .nth(1)
            .and_then(|s| s.split('&').next())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);

        let pending = with_state(|state| {
            let mut result = Vec::new();
            for (principal, notifs) in &state.notifications {
                for n in notifs {
                    if n.id > since_id && !n.read {
                        result.push(format!(
                            r#"{{"principal":"{}","message":"{}","bounty_id":{},"id":{}}}"#,
                            principal.to_text(),
                            n.message.replace('"', r#"\""#).replace('\n', "\\n"),
                            n.bounty_id.map(|id| id.to_string()).unwrap_or_else(|| "null".to_string()),
                            n.id
                        ));
                    }
                }
            }
            result
        });

        let body = format!("[{}]", pending.join(","));
        crate::types::HttpResponse {
            status_code: 200,
            headers: vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Access-Control-Allow-Origin".to_string(), "*".to_string()),
            ],
            body: body.into_bytes(),
        }
    } else {
        crate::types::HttpResponse {
            status_code: 404,
            headers: vec![],
            body: b"Not found".to_vec(),
        }
    }
}

// ══════════════════════════════════════════════
//  Referral System
// ══════════════════════════════════════════════

/// Set referrer for the caller. Can only be called once (first login with ?ref= link).
#[ic_cdk::update]
fn set_referrer(referrer_principal: Principal) {
    let caller = require_authenticated_rate_limited();
    assert!(caller != referrer_principal, "Cannot refer yourself");

    with_state_mut(|state| {
        assert!(!state.referrals.contains_key(&caller), "Referrer already set");

        let now = crate::state::now_from_offset(state.time_offset_ns);
        state.referrals.insert(caller, crate::types::ReferralInfo {
            referred_by: referrer_principal,
            registered_at: now,
        });

        emit_notif(&mut state.notifications, &mut state.next_notification_id, &referrer_principal, "new_invite", None, "Someone signed up with your invite link! You'll earn 50% of platform fees from their activity for 3 months.".to_string());
    });
}

/// Create a custom promo code for the caller.
#[ic_cdk::update]
fn create_promo_code(code: String) {
    let caller = require_authenticated_rate_limited();
    let code = code.trim().to_uppercase();
    assert!(code.len() >= 3, "Code must be at least 3 characters");
    assert!(code.len() <= 20, "Code must be at most 20 characters");
    assert!(code.chars().all(|c| c.is_alphanumeric() || c == '_'), "Code must be alphanumeric (A-Z, 0-9, _)");

    with_state_mut(|state| {
        assert!(!state.principal_to_promo.contains_key(&caller), "You already have a promo code");
        assert!(!state.promo_codes.contains_key(&code), "This code is already taken");
        state.promo_codes.insert(code.clone(), caller);
        state.principal_to_promo.insert(caller, code);
    });
}

/// Resolve a promo code to a principal.
#[ic_cdk::query]
fn resolve_promo_code(code: String) -> Option<Principal> {
    let code = code.trim().to_uppercase();
    with_state(|state| state.promo_codes.get(&code).copied())
}

/// Get caller's promo code.
#[ic_cdk::query]
fn get_my_promo_code() -> Option<String> {
    let caller = require_authenticated();
    with_state(|state| state.principal_to_promo.get(&caller).cloned())
}

/// Set referrer by promo code.
#[ic_cdk::update]
fn set_referrer_by_code(code: String) {
    let caller = require_authenticated_rate_limited();
    let code = code.trim().to_uppercase();

    with_state_mut(|state| {
        let referrer = state.promo_codes.get(&code)
            .copied()
            .unwrap_or_else(|| ic_cdk::trap("Invalid promo code"));
        assert!(caller != referrer, "Cannot refer yourself");
        assert!(!state.referrals.contains_key(&caller), "Referrer already set");

        let now = crate::state::now_from_offset(state.time_offset_ns);
        state.referrals.insert(caller, crate::types::ReferralInfo {
            referred_by: referrer,
            registered_at: now,
        });

        emit_notif(&mut state.notifications, &mut state.next_notification_id, &referrer, "new_invite", None,
            format!("Someone signed up with your promo code {}! You'll earn 50% of platform fees from their activity for 3 months.", code));
    });
}

/// Get referral stats for the caller (as a referrer).
#[ic_cdk::query]
fn get_my_referral_stats() -> crate::types::ReferralStats {
    let caller = require_authenticated();
    with_state(|state| {
        let now = crate::state::now_from_offset(state.time_offset_ns);
        let mut total: u64 = 0;
        let mut active: u64 = 0;
        let mut referred_users = Vec::new();

        for (user_principal, info) in &state.referrals {
            if info.referred_by == caller {
                total += 1;
                if now < info.registered_at + REFERRAL_DURATION_NS {
                    active += 1;
                }
                let profile = state.profiles.get(user_principal);
                let nickname = profile.map(|p| p.nickname.clone()).unwrap_or_default();
                let bounties_created = profile.map(|p| p.bounties_created).unwrap_or(0);
                let bounties_submitted = profile.map(|p| p.bounties_submitted).unwrap_or(0);
                referred_users.push(crate::types::ReferredUserInfo {
                    principal: *user_principal,
                    nickname,
                    registered_at: info.registered_at,
                    bounties_created,
                    bounties_submitted,
                });
            }
        }
        referred_users.sort_by(|a, b| b.registered_at.cmp(&a.registered_at));

        let earnings = state.referral_earnings.get(&caller).cloned().unwrap_or_default();
        let promo_code = state.principal_to_promo.get(&caller).cloned();

        crate::types::ReferralStats {
            promo_code,
            total_referrals: total,
            active_referrals: active,
            total_earned: earnings,
            referred_users,
        }
    })
}

/// Check who referred the caller (if any).
#[ic_cdk::query]
fn get_my_referrer() -> Option<Principal> {
    let caller = require_authenticated();
    with_state(|state| {
        state.referrals.get(&caller).map(|r| r.referred_by)
    })
}

// ══════════════════════════════════════════════
//  Bounty Comments (public discussion)
// ══════════════════════════════════════════════

const MAX_COMMENTS_PER_BOUNTY: usize = 200;
const MAX_COMMENT_LENGTH: usize = 2000;

#[ic_cdk::update]
fn post_comment(bounty_id: BountyId, text: String) {
    let caller = require_authenticated();
    assert!(!text.trim().is_empty(), "Comment cannot be empty");
    assert!(text.len() <= MAX_COMMENT_LENGTH, "Comment too long (max {} chars)", MAX_COMMENT_LENGTH);

    with_state_mut(|state| {
        rate_limit_check(state, &caller);
        assert!(state.bounties.contains_key(&bounty_id), "Bounty not found");

        let now = crate::state::now_from_offset(state.time_offset_ns);
        let comment = crate::types::BountyComment {
            id: state.next_comment_id,
            bounty_id,
            author: caller,
            text: text.trim().to_string(),
            created_at: now,
        };
        state.next_comment_id += 1;

        let comments = state.bounty_comments.entry(bounty_id).or_default();
        comments.push(comment);
        if comments.len() > MAX_COMMENTS_PER_BOUNTY {
            comments.remove(0);
        }

        // Notify bounty creator (if not the commenter)
        let bounty = state.bounties.get(&bounty_id);
        if let Some(b) = bounty {
            let desc = bounty_desc_short(b);
            if b.creator != caller {
                emit_notif(&mut state.notifications, &mut state.next_notification_id, &b.creator, "comment_posted", Some(bounty_id), format!("New comment on \"{}\"", desc));
            }
        }
    });
}

#[ic_cdk::query]
fn get_comments(bounty_id: BountyId) -> Vec<crate::types::BountyComment> {
    with_state(|state| {
        state.bounty_comments.get(&bounty_id).cloned().unwrap_or_default()
    })
}

// ══════════════════════════════════════════════
//  Test Mode (local development only)
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn set_test_mode(enabled: bool) {
    require_admin();
    with_state_mut(|state| {
        state.test_mode = enabled;
    });
}

#[ic_cdk::query]
fn is_test_mode() -> bool {
    crate::state::is_test_mode()
}

/// Time warp: advance virtual clock by `minutes` (test mode only).
/// All deadline checks will see time as (real_time + offset).
#[ic_cdk::update]
fn time_warp(minutes: u64) {
    require_admin();
    assert!(crate::state::is_test_mode(), "Only available in test mode");
    let ns = minutes * 60 * 1_000_000_000;
    with_state_mut(|state| {
        state.time_offset_ns = state.time_offset_ns.saturating_add(ns);
    });
}

#[ic_cdk::query]
fn get_time_offset() -> u64 {
    with_state(|state| state.time_offset_ns / 1_000_000_000 / 60) // return in minutes
}

/// Dev faucet: credit `amount` e8s to caller's deposit balance (test mode only).
#[ic_cdk::update]
fn dev_faucet(token: String, amount: u64) {
    assert!(crate::state::is_test_mode(), "Faucet only available in test mode");
    let caller = ic_cdk::caller();
    let token_id = crate::types::TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));
    let key = (caller, token_id.symbol().to_string());
    with_state_mut(|state| {
        let entry = state.dev_balances.entry(key).or_insert(0);
        *entry = entry.saturating_add(amount);
    });
}

/// Reset all state (test mode only). Wipes bounties, profiles, reputation, evaluator pool.
#[ic_cdk::update]
fn reset_state() {
    require_admin();
    assert!(crate::state::is_test_mode(), "Only available in test mode");
    with_state_mut(|state| {
        state.next_bounty_id = 0;
        state.bounties.clear();
        state.reputation.clear();
        state.profiles.clear();
        state.evaluator_pool.clear();
        // Keep test_mode = true
    });
}

/// Fast-forward a bounty's phase deadlines to now (test mode only).
/// Makes challenge windows, acceptance windows, and BTS deadlines expire immediately,
/// then triggers the corresponding timer callback.
#[ic_cdk::update]
async fn expire_bounty_deadline(bounty_id: BountyId) {
    require_admin();
    assert!(crate::state::is_test_mode(), "Only available in test mode");
    let expired = crate::state::now().saturating_sub(1);
    let phase_kind = with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id)
            .unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        match &bounty.phase {
            BountyPhase::Commit => {
                if bounty.deadline > 0 {
                    bounty.deadline = expired;
                }
                "commit"
            }
            BountyPhase::ChallengeWindow { .. } => {
                bounty.phase = BountyPhase::ChallengeWindow { deadline: expired };
                "challenge"
            }
            BountyPhase::EvaluatorAcceptance { .. } => {
                bounty.phase = BountyPhase::EvaluatorAcceptance { deadline: expired };
                "acceptance"
            }
            BountyPhase::BtsEvaluation { .. } => {
                bounty.phase = BountyPhase::BtsEvaluation { deadline: expired };
                "bts"
            }
            _ => ic_cdk::trap("No deadline to expire in current phase"),
        }
    });

    // Trigger the corresponding callback immediately (awaited for test determinism)
    let bid = bounty_id;
    match phase_kind {
        "challenge" => {
            do_finalize_no_challenge(bid).await;
        }
        "acceptance" => {
            check_acceptance_quorum(bid);
        }
        "bts" => {
            auto_settle(bid);
        }
        _ => {}
    }
}

/// Seed test data: create a bounty with submissions already in place (test mode only).
#[ic_cdk::update]
fn seed_test_bounty(
    bounty_type: String,
    description: String,
    category: String,
    amount: Tokens,
    num_submitters: u8,
    token: String,
) -> BountyId {
    require_authenticated();
    assert!(crate::state::is_test_mode(), "Only available in test mode");
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));

    let caller = ic_cdk::api::msg_caller();
    let bt = match bounty_type.as_str() {
        "BestOfPool" => BountyType::BestOfPool,
        "FirstAccepted" => BountyType::FirstAccepted,
        "Continuous" => BountyType::Continuous,
        _ => ic_cdk::trap("Invalid bounty type"),
    };

    let now = crate::state::now();
    let deadline = now + 24 * 60 * 60 * 1_000_000_000; // 24h from now

    with_state_mut(|state| {
        let id = state.next_bounty_id;
        state.next_bounty_id += 1;

        let mut bounty = Bounty::new(id, bt, token_id, caller, description, category, deadline, amount, true);

        // Create fake submitters with revealed solutions
        for i in 0..num_submitters {
            let sub_principal = Principal::from_slice(&[100 + i, i, i]);
            let solution = format!("Test submission #{} for bounty {}", i + 1, id);
            let hash = {
                use sha2::Digest;
                let mut h = sha2::Sha256::new();
                h.update(solution.as_bytes());
                let result: [u8; 32] = h.finalize().into();
                result
            };
            bounty.commitments.insert(
                sub_principal,
                Commitment {
                    hash,
                    revealed: true,
                    solution_data: Some(solution.into_bytes()),
                },
            );
        }

        state.bounties.insert(id, bounty);
        id
    })
}
