use candid::Principal;
use sha2::{Digest, Sha256};
use std::collections::HashMap;

use crate::state::*;
use crate::types::*;
use crate::types::TokenId;

const MAX_FAILED_TRANSFERS_PER_BOUNTY: usize = 50;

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

fn fisher_yates_select(candidates: &[Principal], n: usize, seed: &[u8]) -> Vec<Principal> {
    let mut pool = candidates.to_vec();
    let count = n.min(pool.len());
    let mut prng_state: [u8; 32] = Sha256::digest(seed).into();

    for i in 0..count {
        let remaining = pool.len() - i;
        let idx = u64::from_le_bytes(prng_state[..8].try_into().unwrap()) as usize % remaining;
        pool.swap(i, i + idx);
        // advance PRNG
        let mut h = Sha256::new();
        h.update(prng_state);
        h.update((i as u64).to_le_bytes());
        prng_state = h.finalize().into();
    }

    pool.truncate(count);
    pool
}

fn get_eligible_evaluators(state: &State, bounty: &Bounty) -> Vec<Principal> {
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
        .filter(|p| get_reputation(state, p, &bounty.category) > 0.0)
        .cloned()
        .collect()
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
) -> BountyId {
    let caller = require_authenticated_rate_limited();
    assert!(amount > 0, "Bounty amount must be > 0");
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
            assert!(deadline > ic_cdk::api::time(), "Deadline must be in the future");
        }
    }

    let proposer_bond = match bt {
        BountyType::Continuous => 0,
        _ => (amount * PROPOSER_BOND_PCT / 100).max(MIN_BOND_E8S),
    };
    let required = amount + proposer_bond;
    crate::ledger::collect_deposit(&token_id, &caller, required)
        .await
        .unwrap_or_else(|e| ic_cdk::trap(&format!("Deposit collection failed: {}", e)));

    with_state_mut(|state| {
        let id = state.next_bounty_id;
        state.next_bounty_id += 1;
        let bounty = Bounty::new(id, bt, token_id, caller, description, category, deadline, amount);
        state.bounties.insert(id, bounty);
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
    let caller = require_authenticated_rate_limited();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller != bounty.creator, "Creator cannot submit");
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
            assert!(ic_cdk::api::time() < bounty.deadline, "Deadline passed");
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

        // For FirstAccepted: trigger immediate evaluation by creator
        // (creator will call propose_evaluation for this single submission)
    });
}

// ══════════════════════════════════════════════
//  FirstAccepted: Creator proposes acceptance
//  (enters challenge window → BTS if disputed)
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn accept_submission(bounty_id: BountyId, submitter: Principal) {
    let caller = require_authenticated();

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

        let now = ic_cdk::api::time();
        bounty.phase = BountyPhase::ChallengeWindow {
            deadline: now + CHALLENGE_WINDOW_NS,
        };

        let bid = bounty_id;
        ic_cdk_timers::set_timer(
            std::time::Duration::from_nanos(CHALLENGE_WINDOW_NS),
            async move { auto_finalize_no_challenge(bid); },
        );
    });
}

#[ic_cdk::update]
fn reject_submission(bounty_id: BountyId, submitter: Principal) {
    let caller = require_authenticated();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller == bounty.creator, "Only creator can reject");
        assert!(
            bounty.bounty_type == BountyType::FirstAccepted || bounty.bounty_type == BountyType::Continuous,
            "Only for FirstAccepted/Continuous bounties"
        );
        assert!(bounty.phase == BountyPhase::Commit, "Bounty not in commit phase");

        // Remove the submission — submitter can resubmit or challenge via propose_evaluation flow
        bounty.commitments.remove(&submitter);
    });
}

// ══════════════════════════════════════════════
//  Continuous: Creator proposes payment for a submission
//  (enters challenge window → BTS if disputed)
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn pay_submission(bounty_id: BountyId, submitter: Principal, amount: Tokens) {
    let caller = require_authenticated();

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

        let now = ic_cdk::api::time();
        bounty.phase = BountyPhase::ChallengeWindow {
            deadline: now + CHALLENGE_WINDOW_NS,
        };

        let bid = bounty_id;
        ic_cdk_timers::set_timer(
            std::time::Duration::from_nanos(CHALLENGE_WINDOW_NS),
            async move { auto_finalize_no_challenge(bid); },
        );
    });
}

// ══════════════════════════════════════════════
//  Cancel Bounty
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn cancel_bounty(bounty_id: BountyId) {
    let caller = require_authenticated();

    let (refund, creator, token) = with_state_mut(|state| {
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
        (bounty.amount + bounty.proposer_bond, bounty.creator, bounty.token.clone())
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
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(
            bounty.bounty_type == BountyType::BestOfPool,
            "Use submit_solution for FirstAccepted/Continuous bounties"
        );
        assert!(bounty.phase == BountyPhase::Commit, "Not in commit phase");
        assert!(ic_cdk::api::time() < bounty.deadline, "Deadline passed");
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
    });
}

// ══════════════════════════════════════════════
//  Reveal Phase
// ══════════════════════════════════════════════

#[ic_cdk::update]
fn reveal(bounty_id: BountyId, solution: Vec<u8>, salt: Vec<u8>) {
    let caller = require_authenticated();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(
            bounty.phase == BountyPhase::Commit || bounty.phase == BountyPhase::Reveal,
            "Not in reveal phase"
        );

        // Transition to Reveal phase on first reveal
        if bounty.phase == BountyPhase::Commit {
            assert!(ic_cdk::api::time() >= bounty.deadline, "Deadline not reached yet");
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
    let caller = require_authenticated();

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

        let now = ic_cdk::api::time();
        bounty.phase = BountyPhase::ChallengeWindow {
            deadline: now + CHALLENGE_WINDOW_NS,
        };

        // Schedule auto-finalize timer for when challenge window expires
        let bid = bounty_id;
        ic_cdk_timers::set_timer(
            std::time::Duration::from_nanos(CHALLENGE_WINDOW_NS),
            async move { auto_finalize_no_challenge(bid); },
        );
    });
}

/// Auto-finalize bounty if challenge window expired with no challenge.
/// Called by timer — does not require authentication.
pub fn auto_finalize_no_challenge(bounty_id: BountyId) {
    let should_finalize = with_state(|state| {
        state.bounties.get(&bounty_id).map_or(false, |b| {
            matches!(b.phase, BountyPhase::ChallengeWindow { deadline } if ic_cdk::api::time() >= deadline)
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
    let caller = require_authenticated();

    // Phase 1: read-only validation (before async gap)
    let (challenger_bond_amount, token) = with_state(|state| {
        let bounty = state.bounties.get(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        assert!(caller != bounty.creator, "Creator cannot challenge own proposal");

        if let BountyPhase::ChallengeWindow { deadline } = bounty.phase {
            assert!(ic_cdk::api::time() < deadline, "Challenge window expired");
        } else {
            ic_cdk::trap("Not in challenge window");
        }

        assert!(
            bounty.commitments.contains_key(&caller),
            "Only submitters can challenge"
        );

        ((bounty.amount * CHALLENGER_BOND_PCT / 100).max(MIN_BOND_E8S), bounty.token.clone())
    });

    // Collect challenger bond deposit
    crate::ledger::collect_deposit(&token, &caller, challenger_bond_amount)
        .await
        .unwrap_or_else(|e| ic_cdk::trap(&format!("Bond deposit failed: {}", e)));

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

        // Select evaluators from pool
        let eligible = get_eligible_evaluators(state, bounty);
        let n_candidates = (MIN_EVALUATORS * EVALUATOR_INVITE_MULTIPLIER).min(eligible.len());
        let selected = fisher_yates_select(&eligible, n_candidates, &seed_bytes);

        // Now mutate
        let bounty = state.bounties.get_mut(&bounty_id).unwrap();

        let challenger_bond = (bounty.amount * CHALLENGER_BOND_PCT / 100).max(MIN_BOND_E8S);
        bounty.challenger = Some(caller);
        bounty.challenger_bond = challenger_bond;
        bounty.invited_evaluators = selected;

        let now = ic_cdk::api::time();
        bounty.phase = BountyPhase::EvaluatorAcceptance {
            deadline: now + EVALUATOR_ACCEPTANCE_NS,
        };

        // Schedule timer for acceptance deadline
        let bid = bounty_id;
        ic_cdk_timers::set_timer(
            std::time::Duration::from_nanos(EVALUATOR_ACCEPTANCE_NS),
            async move { check_acceptance_quorum(bid); },
        );
    });
}

// ══════════════════════════════════════════════
//  Finalize (no challenge)
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn finalize_no_challenge(bounty_id: BountyId) {
    require_authenticated();
    do_finalize_no_challenge(bounty_id).await;
}

async fn do_finalize_no_challenge(bounty_id: BountyId) {
    let result = with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id)?;

        if let BountyPhase::ChallengeWindow { deadline } = bounty.phase {
            if ic_cdk::api::time() < deadline {
                return None;
            }
        } else {
            return None;
        }

        let eval = bounty.proposed_eval.as_ref()?;
        let transfers: Vec<(Principal, u64)> = eval.distribution.iter().map(|(&p, &a)| (p, a)).collect();

        // Merge payouts from this evaluation
        for (&p, &a) in &eval.distribution {
            *bounty.payouts.entry(p).or_insert(0) += a;
        }

        // Track total paid for Continuous
        let eval_total: u64 = eval.distribution.values().sum();
        bounty.total_paid += eval_total;

        // Continuous bounties return to Commit if pool not exhausted
        if bounty.bounty_type == BountyType::Continuous && bounty.total_paid < bounty.amount {
            bounty.phase = BountyPhase::Commit;
        } else {
            bounty.phase = BountyPhase::Settled;
        }
        bounty.proposed_eval = None;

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
    let caller = require_authenticated();

    with_state_mut(|state| {
        if let Some(pool) = state.evaluator_pool.get_mut(&category) {
            pool.retain(|p| *p != caller);
        }
    });
}

// ══════════════════════════════════════════════
//  Evaluator Acceptance
// ══════════════════════════════════════════════

#[ic_cdk::update]
async fn accept_evaluation(bounty_id: BountyId) {
    let caller = require_authenticated();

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
    crate::ledger::collect_deposit(&token, &caller, bond)
        .await
        .unwrap_or_else(|e| ic_cdk::trap(&format!("Bond deposit failed: {}", e)));

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        // Re-validate after async gap
        if !matches!(bounty.phase, BountyPhase::EvaluatorAcceptance { .. }) {
            ic_cdk::trap("Phase changed");
        }
        bounty.evaluators.push(caller);
        bounty.evaluator_bonds.insert(caller, bond);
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
        let now = ic_cdk::api::time();

        if accepted >= MIN_EVALUATORS_FLOOR {
            bounty.phase = BountyPhase::BtsEvaluation {
                deadline: now + EVALUATOR_DEADLINE_NS,
            };
            let bid = bounty_id;
            ic_cdk_timers::set_timer(
                std::time::Duration::from_nanos(EVALUATOR_DEADLINE_NS),
                async move { auto_settle(bid); },
            );
            Vec::new()
        } else {
            // Insufficient → fallback: accept creator's proposal, return bonds
            if let Some(ref eval) = bounty.proposed_eval {
                bounty.payouts = eval.distribution.clone();
            }
            bounty.phase = BountyPhase::Settled;

            let mut refunds: Vec<(Principal, u64)> = Vec::new();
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
    let caller = require_authenticated();

    with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id).unwrap_or_else(|| ic_cdk::trap("Bounty not found"));

        if let BountyPhase::BtsEvaluation { deadline } = bounty.phase {
            assert!(ic_cdk::api::time() < deadline, "BTS deadline passed");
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

    // Compute payouts (with rounding remainder to top scorer)
    let mut payouts: HashMap<Principal, Tokens> = HashMap::new();

    let total_score: f64 = final_scores.values().sum();
    if total_score > 0.0 {
        let mut paid: Tokens = 0;
        let mut best_sub: Option<Principal> = None;
        let mut best_score: f64 = -1.0;

        for (sub, &score) in &final_scores {
            let payout = ((score / total_score) * amount as f64) as Tokens;
            payouts.insert(*sub, payout);
            paid += payout;
            if score > best_score {
                best_score = score;
                best_sub = Some(*sub);
            }
        }

        // Give rounding remainder to top scorer
        let remainder = amount.saturating_sub(paid);
        if remainder > 0 {
            if let Some(top) = best_sub {
                *payouts.entry(top).or_insert(0) += remainder;
            }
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

    // Update evaluator reputation
    if !bts_scores.is_empty() {
        let bts_vals: Vec<f64> = bts_scores.values().copied().collect();
        let s_avg = bts_vals.iter().sum::<f64>() / bts_vals.len() as f64;
        let s_max = bts_vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);

        for eval in &evaluators {
            let s_i = bts_scores.get(eval).copied().unwrap_or(0.0);
            let m_old = get_reputation(state, eval, &category);
            let normalized = if (s_max - s_avg).abs() > 1e-10 {
                (s_i - s_avg) / (s_max - s_avg)
            } else {
                0.0
            };
            let m_new = m_old * 0.95 + 0.15 * normalized;
            update_reputation(state, eval, &category, m_new);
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

    // Return all transfers to execute
    let mut transfers: Vec<(Principal, u64)> = payouts.into_iter().collect();
    // Return evaluator bonds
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
            assert!(ic_cdk::api::time() >= deadline, "BTS deadline not reached");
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
    let caller = require_authenticated();
    crate::ledger::deposit_address(&caller).to_hex()
}

#[ic_cdk::query]
fn get_canister_principal() -> candid::Principal {
    ic_cdk::api::id()
}

#[ic_cdk::update]
async fn withdraw(token: String) -> u64 {
    let caller = require_authenticated();
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));
    crate::ledger::withdraw_deposit(&token_id, &caller)
        .await
        .unwrap_or_else(|e| ic_cdk::trap(&format!("Withdraw failed: {}", e)))
}

#[ic_cdk::update]
async fn get_deposit_balance(token: String) -> u64 {
    let caller = require_authenticated();
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));
    crate::ledger::check_deposit(&token_id, &caller).await
}

#[ic_cdk::update]
async fn get_balance(token: String) -> u64 {
    let caller = require_authenticated();
    let token_id = TokenId::from_str(&token).unwrap_or_else(|| ic_cdk::trap("Invalid token"));
    crate::ledger::icrc1_balance_of(&token_id, &caller).await
}

#[ic_cdk::query]
fn get_bounty(bounty_id: BountyId) -> Option<Bounty> {
    with_state(|state| state.bounties.get(&bounty_id).cloned())
}

#[ic_cdk::query]
fn list_bounties() -> Vec<(BountyId, Bounty)> {
    with_state(|state| state.bounties.iter().map(|(&id, b)| (id, b.clone())).collect())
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
            created_at: ic_cdk::api::time(),
            total_earned: 0,
            total_spent: 0,
            bounties_created: 0,
            bounties_submitted: 0,
            bounties_won: 0,
            evaluations_done: 0,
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
            created_at: ic_cdk::api::time(),
            total_earned: 0,
            total_spent: 0,
            bounties_created: 0,
            bounties_submitted: 0,
            bounties_won: 0,
            evaluations_done: 0,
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
            created_at: ic_cdk::api::time(),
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

    let still_failed: Vec<FailedTransfer> = results
        .into_iter()
        .filter_map(|(to, r)| {
            if let Err(e) = r {
                let amount = pending.iter().find(|ft| ft.to == to).map(|ft| ft.amount).unwrap_or(0);
                Some(FailedTransfer { to, amount, token: token.clone(), error: e })
            } else {
                None
            }
        })
        .collect();

    if !still_failed.is_empty() {
        with_state_mut(|state| {
            if let Some(bounty) = state.bounties.get_mut(&bounty_id) {
                bounty.failed_transfers.extend(still_failed);
                if bounty.failed_transfers.len() > MAX_FAILED_TRANSFERS_PER_BOUNTY {
                    let excess = bounty.failed_transfers.len() - MAX_FAILED_TRANSFERS_PER_BOUNTY;
                    bounty.failed_transfers.drain(..excess);
                }
            }
        });
    }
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
fn expire_bounty_deadline(bounty_id: BountyId) {
    require_admin();
    assert!(crate::state::is_test_mode(), "Only available in test mode");
    let now = ic_cdk::api::time();
    let phase_kind = with_state_mut(|state| {
        let bounty = state.bounties.get_mut(&bounty_id)
            .unwrap_or_else(|| ic_cdk::trap("Bounty not found"));
        match &bounty.phase {
            BountyPhase::Commit => {
                if bounty.deadline > 0 {
                    bounty.deadline = now;
                }
                "commit"
            }
            BountyPhase::ChallengeWindow { .. } => {
                bounty.phase = BountyPhase::ChallengeWindow { deadline: now };
                "challenge"
            }
            BountyPhase::EvaluatorAcceptance { .. } => {
                bounty.phase = BountyPhase::EvaluatorAcceptance { deadline: now };
                "acceptance"
            }
            BountyPhase::BtsEvaluation { .. } => {
                bounty.phase = BountyPhase::BtsEvaluation { deadline: now };
                "bts"
            }
            _ => ic_cdk::trap("No deadline to expire in current phase"),
        }
    });

    // Trigger the corresponding timer callback immediately
    let bid = bounty_id;
    match phase_kind {
        "challenge" => {
            auto_finalize_no_challenge(bid);
        }
        "acceptance" => {
            check_acceptance_quorum(bid);
        }
        "bts" => {
            ic_cdk::spawn(async move { auto_settle(bid); });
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

    let now = ic_cdk::api::time();
    let deadline = now + 24 * 60 * 60 * 1_000_000_000; // 24h from now

    with_state_mut(|state| {
        let id = state.next_bounty_id;
        state.next_bounty_id += 1;

        let mut bounty = Bounty::new(id, bt, token_id, caller, description, category, deadline, amount);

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
