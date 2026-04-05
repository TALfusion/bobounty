use candid::{Nat, Principal};
use ic_ledger_types::{
    AccountIdentifier, Memo, Subaccount, Tokens as LedgerTokens,
    TransferArgs, TransferError, DEFAULT_SUBACCOUNT,
};
use icrc_ledger_types::icrc1::account::Account as Icrc1Account;
use icrc_ledger_types::icrc2::transfer_from::{TransferFromArgs, TransferFromError};

use crate::state::is_test_mode;
use crate::types::{TokenId, token_config};

// ── Helpers ──

fn ledger_id_for(token: &TokenId) -> Principal {
    token_config(token).ledger_canister_id
}

fn transfer_fee_for(token: &TokenId) -> u64 {
    token_config(token).transfer_fee
}

fn canister_account() -> AccountIdentifier {
    AccountIdentifier::new(&ic_cdk::api::canister_self(), &DEFAULT_SUBACCOUNT)
}

fn principal_account(principal: &Principal) -> AccountIdentifier {
    AccountIdentifier::new(principal, &DEFAULT_SUBACCOUNT)
}

fn principal_subaccount(principal: &Principal) -> Subaccount {
    let mut sub = [0u8; 32];
    let bytes = principal.as_slice();
    sub[0] = bytes.len() as u8;
    sub[1..1 + bytes.len()].copy_from_slice(bytes);
    Subaccount(sub)
}

// ── ICP-specific (legacy deposit address) ──

pub fn deposit_address(principal: &Principal) -> AccountIdentifier {
    AccountIdentifier::new(&ic_cdk::api::canister_self(), &principal_subaccount(principal))
}

// ── Balance ──

pub async fn check_deposit(token: &TokenId, principal: &Principal) -> u64 {
    if is_test_mode() {
        let key = (*principal, token.symbol().to_string());
        return crate::state::with_state(|s| {
            s.dev_balances.get(&key).copied().unwrap_or(0)
        });
    }

    let sub = principal_subaccount(principal);
    let ledger = ledger_id_for(token);
    let account = AccountIdentifier::new(&ic_cdk::api::canister_self(), &sub);

    let (balance,): (LedgerTokens,) = ic_cdk::call(
        ledger,
        "account_balance",
        (ic_ledger_types::AccountBalanceArgs { account },),
    )
    .await
    .unwrap_or_else(|e| ic_cdk::trap(&format!("Ledger balance call failed: {:?}", e)));

    balance.e8s()
}

pub async fn icrc1_balance_of(token: &TokenId, principal: &Principal) -> u64 {
    if is_test_mode() {
        let key = (*principal, token.symbol().to_string());
        return crate::state::with_state(|s| {
            s.dev_balances.get(&key).copied().unwrap_or(0)
        });
    }
    let account = Icrc1Account {
        owner: *principal,
        subaccount: None,
    };
    let result: Result<(Nat,), _> =
        ic_cdk::call(ledger_id_for(token), "icrc1_balance_of", (account,)).await;
    match result {
        Ok((nat,)) => nat.0.try_into().unwrap_or(u64::MAX),
        Err(e) => {
            ic_cdk::print(format!("icrc1_balance_of failed: {:?}", e));
            0
        }
    }
}

// ── Collect (subaccount-based deposit) ──

pub async fn collect_deposit(token: &TokenId, principal: &Principal, amount: u64) -> Result<u64, String> {
    if is_test_mode() {
        let key = (*principal, token.symbol().to_string());
        crate::state::with_state_mut(|s| {
            let bal = s.dev_balances.entry(key).or_insert(0);
            if *bal < amount {
                return Err(format!("Insufficient dev balance: have {}, need {}", bal, amount));
            }
            *bal -= amount;
            Ok(0)
        })?;
        return Ok(0);
    }

    let sub = principal_subaccount(principal);
    let ledger = ledger_id_for(token);
    let fee = transfer_fee_for(token);

    // Check balance first — need amount + fee on subaccount
    let balance = check_deposit(token, principal).await;
    if balance < amount + fee {
        return Err(format!(
            "Insufficient deposit: have {}, need {} + {} fee = {}",
            balance, amount, fee, amount + fee
        ));
    }

    let args = TransferArgs {
        memo: Memo(0),
        amount: LedgerTokens::from_e8s(amount),
        fee: LedgerTokens::from_e8s(fee),
        from_subaccount: Some(sub),
        to: canister_account(),
        created_at_time: None,
    };

    let result: Result<u64, TransferError> = ic_ledger_types::transfer(ledger, &args)
        .await
        .map_err(|e| format!("Ledger call failed: {:?}", e))?;

    result.map_err(|e| format!("Transfer failed: {:?}", e))
}

// ── Collect (ICRC-2 approve-based) ──

pub async fn collect_via_icrc2(token: &TokenId, from_principal: &Principal, amount: u64) -> Result<u64, String> {
    if is_test_mode() {
        let key = (*from_principal, token.symbol().to_string());
        crate::state::with_state_mut(|s| {
            let bal = s.dev_balances.entry(key).or_insert(0);
            if *bal < amount {
                return Err(format!("Insufficient dev balance: have {}, need {}", bal, amount));
            }
            *bal -= amount;
            Ok(0)
        })?;
        return Ok(0);
    }
    let args = TransferFromArgs {
        spender_subaccount: None,
        from: Icrc1Account {
            owner: *from_principal,
            subaccount: None,
        },
        to: Icrc1Account {
            owner: ic_cdk::api::canister_self(),
            subaccount: None,
        },
        amount: Nat::from(amount),
        fee: None,
        memo: None,
        created_at_time: None,
    };
    let result: Result<(Result<Nat, TransferFromError>,), _> =
        ic_cdk::call(ledger_id_for(token), "icrc2_transfer_from", (args,)).await;
    match result {
        Ok((Ok(block_idx),)) => {
            let idx: u64 = block_idx.0.try_into().unwrap_or(0);
            Ok(idx)
        }
        Ok((Err(e),)) => Err(format!("{}", e)),
        Err((code, msg)) => Err(format!("Inter-canister call failed ({:?}): {}", code, msg)),
    }
}

// ── Withdraw (subaccount → user's main account) ──

pub async fn withdraw_deposit(token: &TokenId, principal: &Principal) -> Result<u64, String> {
    if is_test_mode() {
        let key = (*principal, token.symbol().to_string());
        let bal = crate::state::with_state(|s| *s.dev_balances.get(&key).unwrap_or(&0));
        if bal == 0 {
            return Err("Nothing to withdraw (test mode balance: 0)".to_string());
        }
        return Ok(0);
    }

    let balance = check_deposit(token, principal).await;
    let fee = transfer_fee_for(token);
    if balance <= fee {
        return Err(format!("Nothing to withdraw (balance: {}, fee: {})", balance, fee));
    }

    let amount = balance - fee;
    let sub = principal_subaccount(principal);
    let ledger = ledger_id_for(token);

    let args = TransferArgs {
        memo: Memo(0),
        amount: LedgerTokens::from_e8s(amount),
        fee: LedgerTokens::from_e8s(fee),
        from_subaccount: Some(sub),
        to: principal_account(principal),
        created_at_time: None,
    };

    let result: Result<u64, TransferError> = ic_ledger_types::transfer(ledger, &args)
        .await
        .map_err(|e| format!("Ledger call failed: {:?}", e))?;

    result.map_err(|e| format!("Transfer failed: {:?}", e))
}

// ── Send ──

pub async fn send_tokens(token: &TokenId, to: &Principal, amount: u64) -> Result<u64, String> {
    if amount == 0 {
        return Ok(0);
    }

    if is_test_mode() {
        return Ok(0);
    }

    let ledger = ledger_id_for(token);
    let fee = transfer_fee_for(token);
    let args = TransferArgs {
        memo: Memo(0),
        amount: LedgerTokens::from_e8s(amount),
        fee: LedgerTokens::from_e8s(fee),
        from_subaccount: None,
        to: principal_account(to),
        created_at_time: None,
    };

    let result: Result<u64, TransferError> = ic_ledger_types::transfer(ledger, &args)
        .await
        .map_err(|e| format!("Ledger call failed: {:?}", e))?;

    result.map_err(|e| format!("Transfer failed: {:?}", e))
}

pub async fn send_tokens_to_account(token: &TokenId, to: &AccountIdentifier, amount: u64) -> Result<u64, String> {
    if amount == 0 { return Ok(0); }
    if is_test_mode() { return Ok(0); }
    let ledger = ledger_id_for(token);
    let fee = transfer_fee_for(token);
    let args = TransferArgs {
        memo: Memo(0),
        amount: LedgerTokens::from_e8s(amount),
        fee: LedgerTokens::from_e8s(fee),
        from_subaccount: None,
        to: *to,
        created_at_time: None,
    };
    let result: Result<u64, TransferError> = ic_ledger_types::transfer(ledger, &args)
        .await
        .map_err(|e| format!("Ledger call failed: {:?}", e))?;
    result.map_err(|e| format!("Transfer failed: {:?}", e))
}

pub async fn send_tokens_batch(token: &TokenId, payouts: &[(Principal, u64)]) -> Vec<(Principal, Result<u64, String>)> {
    if is_test_mode() {
        return payouts.iter().map(|&(p, _)| (p, Ok(0))).collect();
    }

    let mut results = Vec::new();
    for &(ref to, amount) in payouts {
        let r = send_tokens(token, to, amount).await;
        results.push((*to, r));
    }
    results
}
