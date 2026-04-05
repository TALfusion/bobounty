use candid::Principal;
use std::collections::HashMap;

use crate::types::*;

/// Compute BTS scores for all evaluators.
/// Returns: evaluator → BTS score (S_i)
pub fn compute_bts_scores(
    reports: &HashMap<Principal, EvaluatorReport>,
    submissions: &[Principal],
) -> HashMap<Principal, f64> {
    let evaluators: Vec<Principal> = reports.keys().cloned().collect();
    let n = evaluators.len();
    if n < 2 {
        return evaluators.into_iter().map(|e| (e, 1.0)).collect();
    }

    let mut bts_scores: HashMap<Principal, f64> = HashMap::new();

    for &eval_i in &evaluators {
        let report_i = &reports[&eval_i];
        let mut total_score = 0.0;

        for sub in submissions {
            let s_i = *report_i.scores.get(sub).unwrap_or(&50) as usize;

            // ── Prediction score: log p_i[s_{-i}] ──
            // s_{-i} = leave-one-out consensus (average of others' scores, rounded)
            let others_scores: Vec<u8> = evaluators
                .iter()
                .filter(|&&e| e != eval_i)
                .filter_map(|e| reports[e].scores.get(sub).copied())
                .collect();

            if others_scores.is_empty() {
                continue;
            }

            let s_minus_i =
                (others_scores.iter().map(|&s| s as f64).sum::<f64>() / others_scores.len() as f64)
                    .round() as usize;
            let s_minus_i = s_minus_i.min(100);

            let pred_i = report_i
                .predictions
                .get(sub)
                .and_then(|p| p.get(s_minus_i).copied())
                .unwrap_or(1e-10)
                .max(1e-10);

            let prediction_score = pred_i.ln();

            // ── Information score: log(freq(s_i) / E_{k≠i}[p_k(s_i)]) ──
            let freq = others_scores.iter().filter(|&&s| s as usize == s_i).count() as f64
                / others_scores.len() as f64;
            let freq = freq.max(1e-10);

            let pred_values: Vec<f64> = evaluators
                .iter()
                .filter(|&&e| e != eval_i)
                .filter_map(|e| {
                    reports[e]
                        .predictions
                        .get(sub)
                        .and_then(|p| p.get(s_i).copied())
                })
                .collect();

            let expected_pred = if pred_values.is_empty() {
                1e-10
            } else {
                (pred_values.iter().sum::<f64>() / pred_values.len() as f64).max(1e-10)
            };

            let information_score = (freq / expected_pred).ln();

            total_score += prediction_score + BTS_LAMBDA * information_score;
        }

        bts_scores.insert(eval_i, total_score);
    }

    bts_scores
}

/// Compute final weighted scores for each submission after BTS.
pub fn compute_final_scores(
    reports: &HashMap<Principal, EvaluatorReport>,
    bts_scores: &HashMap<Principal, f64>,
    reputation: &HashMap<Principal, f64>, // evaluator → m
    submissions: &[Principal],
) -> HashMap<Principal, f64> {
    let mut final_scores: HashMap<Principal, f64> = HashMap::new();

    // Check if all BTS scores are effectively equal (all zero or same)
    let bts_vals: Vec<f64> = reports.keys().map(|e| bts_scores.get(e).copied().unwrap_or(0.0)).collect();
    let bts_max = bts_vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let bts_min = bts_vals.iter().cloned().fold(f64::INFINITY, f64::min);
    let all_bts_equal = (bts_max - bts_min).abs() < 1e-10;

    for sub in submissions {
        let mut weighted_sum = 0.0;
        let mut weight_sum = 0.0;

        for (eval, report) in reports {
            let m = reputation.get(eval).copied().unwrap_or(0.0);
            let s = bts_scores.get(eval).copied().unwrap_or(0.0);

            // RBTS: w = m × S (negative S → negative weight → penalty)
            // Fallback to reputation-only if can't differentiate
            let all_non_positive = bts_max <= 0.0;
            let w = if all_bts_equal || all_non_positive {
                m.max(0.05) // min weight for fallback
            } else {
                let raw_w = m * s;
                // Only include positive weights in consensus
                // Negative weights are penalized via bond redistribution, not here
                raw_w.max(0.0)
            };

            let score = *report.scores.get(sub).unwrap_or(&0) as f64;
            weighted_sum += w * score;
            weight_sum += w;
        }

        let final_score = if weight_sum > 0.0 {
            weighted_sum / weight_sum
        } else {
            0.0
        };
        final_scores.insert(*sub, final_score);
    }

    final_scores
}

#[cfg(test)]
mod tests {
    use super::*;
    use candid::Principal;

    fn p(n: u8) -> Principal {
        Principal::from_slice(&[n])
    }

    fn uniform_pred() -> Vec<f64> {
        vec![1.0 / 101.0; 101]
    }

    fn gaussian_pred(center: u8, sigma: f64) -> Vec<f64> {
        let mut raw = vec![0.0; 101];
        let mut sum = 0.0;
        for i in 0..=100 {
            let v = (-(((i as f64) - center as f64) / sigma).powi(2) / 2.0).exp();
            raw[i] = v;
            sum += v;
        }
        for v in raw.iter_mut() { *v /= sum; }
        raw
    }

    fn make_report(scores: &[(Principal, u8)], preds: &[(Principal, Vec<f64>)]) -> EvaluatorReport {
        EvaluatorReport {
            scores: scores.iter().cloned().collect(),
            predictions: preds.iter().cloned().collect(),
        }
    }

    #[test]
    fn test_single_evaluator_returns_default() {
        let sub = p(10);
        let eval = p(1);
        let mut reports = HashMap::new();
        reports.insert(eval, make_report(&[(sub, 80)], &[(sub, uniform_pred())]));

        let scores = compute_bts_scores(&reports, &[sub]);
        assert_eq!(scores.len(), 1);
        assert_eq!(scores[&eval], 1.0); // single evaluator → default score
    }

    #[test]
    fn test_agreeing_evaluators_similar_scores() {
        let sub = p(10);
        let e1 = p(1);
        let e2 = p(2);
        let e3 = p(3);

        // All agree: score ~70, prediction centered on 70
        let pred = gaussian_pred(70, 10.0);
        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 70)], &[(sub, pred.clone())]));
        reports.insert(e2, make_report(&[(sub, 72)], &[(sub, pred.clone())]));
        reports.insert(e3, make_report(&[(sub, 68)], &[(sub, pred.clone())]));

        let scores = compute_bts_scores(&reports, &[sub]);
        assert_eq!(scores.len(), 3);

        // All honest and agreeing → scores should be similar (within a range of each other)
        let vals: Vec<f64> = scores.values().copied().collect();
        let spread = vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            - vals.iter().cloned().fold(f64::INFINITY, f64::min);
        assert!(spread < 5.0, "Agreeing evaluators should have similar scores, spread={}", spread);
    }

    #[test]
    fn test_dishonest_evaluator_penalized() {
        let sub = p(10);
        // 7 honest evaluators scoring ~75, 1 dishonest scoring 10
        let honest_ids: Vec<Principal> = (1..=7).map(p).collect();
        let dishonest = p(8);

        let honest_pred = gaussian_pred(75, 8.0);
        let dishonest_pred = gaussian_pred(10, 8.0);

        let mut reports = HashMap::new();
        let honest_scores_vals = [74, 76, 73, 77, 75, 72, 76];
        for (i, &eid) in honest_ids.iter().enumerate() {
            reports.insert(eid, make_report(
                &[(sub, honest_scores_vals[i])],
                &[(sub, honest_pred.clone())],
            ));
        }
        reports.insert(dishonest, make_report(&[(sub, 10)], &[(sub, dishonest_pred)]));

        let scores = compute_bts_scores(&reports, &[sub]);

        let avg_honest: f64 = honest_ids.iter().map(|e| scores[e]).sum::<f64>() / honest_ids.len() as f64;
        let s_dishonest = scores[&dishonest];

        // With enough honest evaluators, dishonest should have worse prediction score
        // since their prediction (centered at 10) badly predicts the consensus (~75)
        assert!(
            s_dishonest < avg_honest,
            "Dishonest should score lower with enough honest evaluators: honest_avg={:.2}, dishonest={:.2}",
            avg_honest, s_dishonest
        );
    }

    #[test]
    fn test_multiple_submissions() {
        let sub1 = p(10);
        let sub2 = p(11);
        let e1 = p(1);
        let e2 = p(2);

        let pred1 = gaussian_pred(80, 10.0);
        let pred2 = gaussian_pred(40, 10.0);

        let mut reports = HashMap::new();
        reports.insert(e1, make_report(
            &[(sub1, 80), (sub2, 40)],
            &[(sub1, pred1.clone()), (sub2, pred2.clone())],
        ));
        reports.insert(e2, make_report(
            &[(sub1, 78), (sub2, 42)],
            &[(sub1, pred1.clone()), (sub2, pred2.clone())],
        ));

        let bts = compute_bts_scores(&reports, &[sub1, sub2]);
        assert_eq!(bts.len(), 2);

        // Both should have reasonable scores
        for (_, &s) in &bts {
            assert!(s.is_finite(), "BTS score should be finite");
        }
    }

    #[test]
    fn test_final_scores_weighted() {
        let sub = p(10);
        let e1 = p(1);
        let e2 = p(2);

        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 90)], &[(sub, uniform_pred())]));
        reports.insert(e2, make_report(&[(sub, 50)], &[(sub, uniform_pred())]));

        let mut bts_scores = HashMap::new();
        bts_scores.insert(e1, 2.0); // high BTS
        bts_scores.insert(e2, 0.5); // low BTS

        let mut reputation = HashMap::new();
        reputation.insert(e1, 1.5);
        reputation.insert(e2, 0.8);

        let final_scores = compute_final_scores(&reports, &bts_scores, &reputation, &[sub]);

        let fs = final_scores[&sub];
        // e1 weight = 1.5 * 2.0 = 3.0, score 90
        // e2 weight = 0.8 * 0.5 = 0.4, score 50
        // expected = (3.0*90 + 0.4*50) / (3.0 + 0.4) = (270 + 20) / 3.4 = 85.29...
        assert!((fs - 85.29).abs() < 0.5, "Final score should be ~85.29, got {}", fs);
    }

    #[test]
    fn test_negative_bts_zero_weight() {
        let sub = p(10);
        let e1 = p(1);
        let e2 = p(2);

        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 90)], &[(sub, uniform_pred())]));
        reports.insert(e2, make_report(&[(sub, 10)], &[(sub, uniform_pred())]));

        let mut bts_scores = HashMap::new();
        bts_scores.insert(e1, 1.0);
        bts_scores.insert(e2, -3.0); // negative → should get zero weight

        let mut reputation = HashMap::new();
        reputation.insert(e1, 1.0);
        reputation.insert(e2, 1.0);

        let final_scores = compute_final_scores(&reports, &bts_scores, &reputation, &[sub]);

        // Only e1 contributes (e2 has negative BTS → 0 weight)
        let fs = final_scores[&sub];
        assert!((fs - 90.0).abs() < 0.01, "Should be ~90 since e2 has zero weight, got {}", fs);
    }

    // ══════════════════════════════════════════════
    //  EDGE CASE TESTS
    // ══════════════════════════════════════════════

    #[test]
    fn test_all_scores_identical() {
        // Every evaluator gives exactly the same score
        let sub = p(10);
        let evals: Vec<Principal> = (1..=5).map(p).collect();
        let pred = gaussian_pred(60, 10.0);
        let mut reports = HashMap::new();
        for &e in &evals {
            reports.insert(e, make_report(&[(sub, 60)], &[(sub, pred.clone())]));
        }
        let bts = compute_bts_scores(&reports, &[sub]);
        // Should not panic, all scores finite
        for (_, &s) in &bts { assert!(s.is_finite(), "Score not finite: {}", s); }

        // Final scores should be 60
        let rep: HashMap<Principal, f64> = evals.iter().map(|&e| (e, 1.0)).collect();
        let final_s = compute_final_scores(&reports, &bts, &rep, &[sub]);
        assert!((final_s[&sub] - 60.0).abs() < 0.01, "Expected 60, got {}", final_s[&sub]);
    }

    #[test]
    fn test_two_evaluators_minimum() {
        let sub = p(10);
        let e1 = p(1);
        let e2 = p(2);
        let pred = gaussian_pred(50, 15.0);
        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 50)], &[(sub, pred.clone())]));
        reports.insert(e2, make_report(&[(sub, 52)], &[(sub, pred.clone())]));

        let bts = compute_bts_scores(&reports, &[sub]);
        assert_eq!(bts.len(), 2);
        for (_, &s) in &bts { assert!(s.is_finite()); }
    }

    #[test]
    fn test_extreme_scores_0_and_100() {
        let sub = p(10);
        let e1 = p(1);
        let e2 = p(2);
        let e3 = p(3);
        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 0)], &[(sub, gaussian_pred(0, 5.0))]));
        reports.insert(e2, make_report(&[(sub, 100)], &[(sub, gaussian_pred(100, 5.0))]));
        reports.insert(e3, make_report(&[(sub, 50)], &[(sub, gaussian_pred(50, 10.0))]));

        let bts = compute_bts_scores(&reports, &[sub]);
        for (_, &s) in &bts { assert!(s.is_finite(), "Not finite: {}", s); }
    }

    #[test]
    fn test_all_zero_scores() {
        let sub = p(10);
        let evals: Vec<Principal> = (1..=3).map(p).collect();
        let pred = gaussian_pred(0, 5.0);
        let mut reports = HashMap::new();
        for &e in &evals {
            reports.insert(e, make_report(&[(sub, 0)], &[(sub, pred.clone())]));
        }
        let bts = compute_bts_scores(&reports, &[sub]);
        for (_, &s) in &bts { assert!(s.is_finite()); }

        let rep: HashMap<Principal, f64> = evals.iter().map(|&e| (e, 1.0)).collect();
        let final_s = compute_final_scores(&reports, &bts, &rep, &[sub]);
        assert!((final_s[&sub] - 0.0).abs() < 0.01, "Expected 0, got {}", final_s[&sub]);
    }

    #[test]
    fn test_all_hundred_scores() {
        let sub = p(10);
        let evals: Vec<Principal> = (1..=3).map(p).collect();
        let pred = gaussian_pred(100, 5.0);
        let mut reports = HashMap::new();
        for &e in &evals {
            reports.insert(e, make_report(&[(sub, 100)], &[(sub, pred.clone())]));
        }
        let bts = compute_bts_scores(&reports, &[sub]);
        for (_, &s) in &bts { assert!(s.is_finite()); }

        let rep: HashMap<Principal, f64> = evals.iter().map(|&e| (e, 1.0)).collect();
        let final_s = compute_final_scores(&reports, &bts, &rep, &[sub]);
        assert!((final_s[&sub] - 100.0).abs() < 0.01, "Expected 100, got {}", final_s[&sub]);
    }

    #[test]
    fn test_zero_reputation_evaluator() {
        let sub = p(10);
        let e1 = p(1);
        let e2 = p(2);
        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 90)], &[(sub, uniform_pred())]));
        reports.insert(e2, make_report(&[(sub, 10)], &[(sub, uniform_pred())]));

        let mut bts_scores = HashMap::new();
        bts_scores.insert(e1, 1.0);
        bts_scores.insert(e2, 1.0);

        let mut reputation = HashMap::new();
        reputation.insert(e1, 1.0);
        reputation.insert(e2, 0.0); // zero reputation

        let final_s = compute_final_scores(&reports, &bts_scores, &reputation, &[sub]);
        // RBTS: BTS scores equal → fallback → e1 w=max(1.0,0.05)=1.0, e2 w=max(0.0,0.05)=0.05
        // (1.0*90 + 0.05*10) / 1.05 ≈ 86.2 — e2 has minimal but non-zero influence
        assert!((final_s[&sub] - 86.2).abs() < 1.0);
    }

    #[test]
    fn test_all_zero_reputation_fallback() {
        let sub = p(10);
        let e1 = p(1);
        let e2 = p(2);
        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 90)], &[(sub, uniform_pred())]));
        reports.insert(e2, make_report(&[(sub, 10)], &[(sub, uniform_pred())]));

        let mut bts_scores = HashMap::new();
        bts_scores.insert(e1, 1.0);
        bts_scores.insert(e2, 1.0);

        let mut reputation = HashMap::new();
        reputation.insert(e1, 0.0);
        reputation.insert(e2, 0.0);

        let final_s = compute_final_scores(&reports, &bts_scores, &reputation, &[sub]);
        // RBTS: both m=0 but BTS positive → w=0*1=0 for both
        // Both have zero weight → fallback doesn't apply (BTS scores differ)
        // Actually both w=0 → final=0 OR use fallback. BTS equal? No, both=1.0 → equal → fallback to min weight
        // Fallback: w=0.05 each → (0.05*90 + 0.05*10) / (0.05+0.05) = 50
        assert!((final_s[&sub] - 50.0).abs() < 0.5);
    }

    #[test]
    fn test_all_negative_bts_fallback() {
        let sub = p(10);
        let e1 = p(1);
        let e2 = p(2);
        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 80)], &[(sub, uniform_pred())]));
        reports.insert(e2, make_report(&[(sub, 60)], &[(sub, uniform_pred())]));

        let mut bts_scores = HashMap::new();
        bts_scores.insert(e1, -5.0);
        bts_scores.insert(e2, -3.0);

        let mut reputation = HashMap::new();
        reputation.insert(e1, 1.5);
        reputation.insert(e2, 0.8);

        let final_s = compute_final_scores(&reports, &bts_scores, &reputation, &[sub]);
        // All BTS negative → fallback to reputation-only
        // e1: w=1.5, score=80. e2: w=0.8, score=60
        // expected = (1.5*80 + 0.8*60) / (1.5+0.8) = (120+48)/2.3 = 73.04
        assert!((final_s[&sub] - 73.04).abs() < 0.5, "Expected ~73, got {}", final_s[&sub]);
    }

    #[test]
    fn test_missing_prediction_for_submission() {
        let sub1 = p(10);
        let sub2 = p(11);
        let e1 = p(1);
        let e2 = p(2);
        let mut reports = HashMap::new();
        // e1 has predictions for both, e2 only for sub1
        reports.insert(e1, make_report(
            &[(sub1, 70), (sub2, 40)],
            &[(sub1, gaussian_pred(70, 10.0)), (sub2, gaussian_pred(40, 10.0))],
        ));
        reports.insert(e2, make_report(
            &[(sub1, 72), (sub2, 42)],
            &[(sub1, gaussian_pred(72, 10.0))], // missing sub2 prediction
        ));

        let bts = compute_bts_scores(&reports, &[sub1, sub2]);
        for (_, &s) in &bts { assert!(s.is_finite(), "Not finite: {}", s); }
    }

    #[test]
    fn test_missing_score_for_submission() {
        let sub1 = p(10);
        let sub2 = p(11);
        let e1 = p(1);
        let e2 = p(2);
        let mut reports = HashMap::new();
        // e1 scores both, e2 only scores sub1
        reports.insert(e1, make_report(
            &[(sub1, 70), (sub2, 40)],
            &[(sub1, gaussian_pred(70, 10.0)), (sub2, gaussian_pred(40, 10.0))],
        ));
        reports.insert(e2, make_report(
            &[(sub1, 72)], // missing sub2 score → defaults to 50
            &[(sub1, gaussian_pred(72, 10.0)), (sub2, gaussian_pred(50, 10.0))],
        ));

        let bts = compute_bts_scores(&reports, &[sub1, sub2]);
        for (_, &s) in &bts { assert!(s.is_finite()); }
    }

    #[test]
    fn test_empty_submissions_list() {
        let e1 = p(1);
        let e2 = p(2);
        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[], &[]));
        reports.insert(e2, make_report(&[], &[]));

        let bts = compute_bts_scores(&reports, &[]);
        // No submissions → BTS scores are 0 (no iterations)
        for (_, &s) in &bts { assert_eq!(s, 0.0); }
    }

    #[test]
    fn test_empty_reports() {
        let sub = p(10);
        let reports: HashMap<Principal, EvaluatorReport> = HashMap::new();
        let bts = compute_bts_scores(&reports, &[sub]);
        assert!(bts.is_empty());
    }

    #[test]
    fn test_many_submissions_many_evaluators() {
        // Stress test: 10 submissions, 10 evaluators
        let subs: Vec<Principal> = (10..20).map(p).collect();
        let evals: Vec<Principal> = (1..=10).map(p).collect();
        let mut reports = HashMap::new();
        for (ei, &e) in evals.iter().enumerate() {
            let scores: Vec<(Principal, u8)> = subs.iter()
                .enumerate()
                .map(|(si, &s)| (s, ((50 + si * 5 + ei * 2) % 100) as u8))
                .collect();
            let preds: Vec<(Principal, Vec<f64>)> = scores.iter()
                .map(|&(s, sc)| (s, gaussian_pred(sc, 12.0)))
                .collect();
            reports.insert(e, make_report(&scores, &preds));
        }
        let bts = compute_bts_scores(&reports, &subs);
        assert_eq!(bts.len(), 10);
        for (_, &s) in &bts { assert!(s.is_finite()); }

        let rep: HashMap<Principal, f64> = evals.iter().map(|&e| (e, 0.8)).collect();
        let final_s = compute_final_scores(&reports, &bts, &rep, &subs);
        assert_eq!(final_s.len(), 10);
        for (_, &s) in &final_s {
            assert!(s.is_finite());
            assert!(s >= 0.0 && s <= 100.0, "Score out of range: {}", s);
        }
    }

    #[test]
    fn test_all_equal_bts_uses_reputation_fallback() {
        let sub = p(10);
        let e1 = p(1);

        let mut reports = HashMap::new();
        reports.insert(e1, make_report(&[(sub, 80)], &[(sub, uniform_pred())]));

        let mut bts_scores = HashMap::new();
        bts_scores.insert(e1, -1.0); // single evaluator → all BTS equal → fallback to reputation

        let mut reputation = HashMap::new();
        reputation.insert(e1, 1.0);

        let final_scores = compute_final_scores(&reports, &bts_scores, &reputation, &[sub]);
        // With fallback, uses reputation weight (1.0) → score = 80
        assert!((final_scores[&sub] - 80.0).abs() < 0.01);
    }
}
