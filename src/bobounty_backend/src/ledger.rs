use candid::{Nat, Principal};
use ic_ledger_types::{
    AccountIdentifier, Memo, Subaccount, Tokens as LedgerTokens,
    TransferArgs, TransferError, DEFAULT_SUBACCOUNT, MAINNET_LEDGER_CANISTER_ID,
};
use icrc_ledger_types::icrc1::account::Account as Icrc1Account;
use icrc_ledger_types::icrc2::transfer_from::{TransferFromArgs, TransferFromError};

use crate::state::is_test_mode;

const TRANSFER_FEE: u64 = 10_000; // 0.0001 ICP

fn canister_account() -> AccountIdentifier {
    AccountIdentifier::new(&ic_cdk::api::id(), &DEFAULT_SUBACCOUNT)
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

pub fn deposit_address(principal: &Principal) -> AccountIdentifier {
    AccountIdentifier::new(&ic_cdk::api::id(), &principal_subaccount(principal))
}

pub async fn check_deposit(principal: &Principal) -> u64 {
    if is_test_mode() {
        return u64::MAX; // unlimited balance in test mode
    }

    let sub = principal_subaccount(principal);
    let account = AccountIdentifier::new(&ic_cdk::api::id(), &sub);
    let ledger = ledger_id();

    let (balance,): (LedgerTokens,) = ic_cdk::call(
        ledger,
        "account_balance",
        (ic_ledger_types::AccountBalanceArgs { account },),
    )
    .await
    .unwrap_or_else(|e| ic_cdk::trap(&format!("Ledger balance call failed: {:?}", e)));

    balance.e8s()
}

pub async fn collect_deposit(principal: &Principal, amount: u64) -> Result<u64, String> {
    if is_test_mode() {
        return Ok(0); // skip in test mode
    }

    let sub = principal_subaccount(principal);
    let ledger = ledger_id();

    let args = TransferArgs {
        memo: Memo(0),
        amount: LedgerTokens::from_e8s(amount),
        fee: LedgerTokens::from_e8s(TRANSFER_FEE),
        from_subaccount: Some(sub),
        to: canister_account(),
        created_at_time: None,
    };

    let result: Result<u64, TransferError> = ic_ledger_types::transfer(ledger, &args)
        .await
        .map_err(|e| format!("Ledger call failed: {:?}", e))?;

    result.map_err(|e| format!("Transfer failed: {:?}", e))
}

pub async fn send_icp(to: &Principal, amount: u64) -> Result<u64, String> {
    if amount == 0 {
        return Ok(0);
    }

    if is_test_mode() {
        return Ok(0); // skip in test mode
    }

    let ledger = ledger_id();
    let args = TransferArgs {
        memo: Memo(0),
        amount: LedgerTokens::from_e8s(amount),
        fee: LedgerTokens::from_e8s(TRANSFER_FEE),
        from_subaccount: None,
        to: principal_account(to),
        created_at_time: None,
    };

    let result: Result<u64, TransferError> = ic_ledger_types::transfer(ledger, &args)
        .await
        .map_err(|e| format!("Ledger call failed: {:?}", e))?;

    result.map_err(|e| format!("Transfer failed: {:?}", e))
}

pub async fn send_icp_batch(payouts: &[(Principal, u64)]) -> Vec<(Principal, Result<u64, String>)> {
    if is_test_mode() {
        return payouts.iter().map(|&(p, _)| (p, Ok(0))).collect();
    }

    let mut results = Vec::new();
    for &(ref to, amount) in payouts {
        let r = send_icp(to, amount).await;
        results.push((*to, r));
    }
    results
}

fn ledger_id() -> Principal {
    MAINNET_LEDGER_CANISTER_ID
}

// ── ICRC-2 ──

pub async fn icrc1_balance_of(principal: &Principal) -> u64 {
    if is_test_mode() {
        return u64::MAX;
    }
    let account = Icrc1Account {
        owner: *principal,
        subaccount: None,
    };
    let result: Result<(Nat,), _> =
        ic_cdk::call(ledger_id(), "icrc1_balance_of", (account,)).await;
    match result {
        Ok((nat,)) => nat.0.try_into().unwrap_or(u64::MAX),
        Err(e) => {
            ic_cdk::print(format!("icrc1_balance_of failed: {:?}", e));
            0
        }
    }
}

pub async fn collect_via_icrc2(from_principal: &Principal, amount: u64) -> Result<u64, String> {
    if is_test_mode() {
        return Ok(0);
    }
    let args = TransferFromArgs {
        spender_subaccount: None,
        from: Icrc1Account {
            owner: *from_principal,
            subaccount: None,
        },
        to: Icrc1Account {
            owner: ic_cdk::api::id(),
            subaccount: None,
        },
        amount: Nat::from(amount),
        fee: None,
        memo: None,
        created_at_time: None,
    };
    let result: Result<(Result<Nat, TransferFromError>,), _> =
        ic_cdk::call(ledger_id(), "icrc2_transfer_from", (args,)).await;
    match result {
        Ok((Ok(block_idx),)) => {
            let idx: u64 = block_idx.0.try_into().unwrap_or(0);
            Ok(idx)
        }
        Ok((Err(e),)) => Err(format!("{}", e)),
        Err((code, msg)) => Err(format!("Inter-canister call failed ({:?}): {}", code, msg)),
    }
}
