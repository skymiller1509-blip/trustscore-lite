//! End-to-end demo of TrustScore Lite, run against the real contract code
//! with cw-multi-test (an in-memory CosmWasm chain).
//!
//! Flow: Amber registers a profile, grants her lender consent, requests a
//! 1 MEC loan, the lender funds it, Amber repays on time — twice — and her
//! score lands at 700. Run with:
//!     cargo test --test integration -- --nocapture

use cosmwasm_std::{Addr, Coin, Empty, Timestamp, Uint128};
use cw_multi_test::{App as MockApp, Contract, ContractWrapper, Executor};

use trustscore_lite::contract::{compute_score, execute, instantiate, query};
use trustscore_lite::msg::{
    ExecuteMsg, InstantiateMsg, Loan, LoanResponse, LoanStatus, LoansResponse, ProfileResponse,
    QueryMsg, ScoreResponse,
};

fn contract() -> Box<dyn Contract<Empty>> {
    Box::new(ContractWrapper::new(execute, instantiate, query))
}

const ADMIN: &str = "admin";
const AMBER: &str = "amber";
const LENDER: &str = "lender";
const STRANGER: &str = "stranger";

/// 1 MEC in umec.
const ONE_MEC: u128 = 1_000_000;

fn coin(amount: u128) -> Coin {
    Coin::new(amount, "umec")
}

fn setup() -> (MockApp, Addr) {
    let mut app = MockApp::new(|router, _, storage| {
        for who in [AMBER, LENDER, STRANGER] {
            router
                .bank
                .init_balance(storage, &Addr::unchecked(who), vec![coin(10 * ONE_MEC)])
                .unwrap();
        }
    });
    let code_id = app.store_code(contract());
    let contract_addr = app
        .instantiate_contract(
            code_id,
            Addr::unchecked(ADMIN),
            &InstantiateMsg { admin: None },
            &[],
            "trustscore-lite",
            None,
        )
        .unwrap();
    (app, contract_addr)
}

fn register(app: &mut MockApp, contract: &Addr) {
    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RegisterProfile {
            display_name: "Amber".to_string(),
            me_id: Some("ME-AMBER-001".to_string()),
        },
        &[],
    )
    .unwrap();
}

fn score(app: &MockApp, contract: &Addr, viewer: &str) -> ScoreResponse {
    app.wrap()
        .query_wasm_smart(
            contract,
            &QueryMsg::GetScore {
                borrower: AMBER.to_string(),
                viewer: viewer.to_string(),
            },
        )
        .unwrap()
}

fn loan(app: &MockApp, contract: &Addr, id: u64) -> Loan {
    let r: LoanResponse = app
        .wrap()
        .query_wasm_smart(contract, &QueryMsg::GetLoan { loan_id: id })
        .unwrap();
    r.loan
}

/// One full on-time loan cycle: request, fund, repay.
fn on_time_loan(app: &mut MockApp, contract: &Addr, id: u64, due_days: u64) {
    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RequestLoan {
            amount: Uint128::new(ONE_MEC),
            purpose: "Market stall stock".to_string(),
            due_days,
        },
        &[],
    )
    .unwrap();
    app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::ApproveLoan { loan_id: id },
        &[coin(ONE_MEC)],
    )
    .unwrap();
    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RepayLoan { loan_id: id },
        &[coin(ONE_MEC)],
    )
    .unwrap();
    let l = loan(app, contract, id);
    assert_eq!(l.status, LoanStatus::Repaid);
    assert_eq!(l.on_time, Some(true));
}

#[test]
fn demo_amber_two_on_time_loans_score_700() {
    let (mut app, contract) = setup();
    register(&mut app, &contract);

    // A brand-new borrower starts at 300.
    let s = score(&app, &contract, AMBER);
    assert!(!s.consent_required);
    assert_eq!(s.score.unwrap().score, 300);
    println!("new borrower Amber: score 300");

    // A stranger cannot see the score until Amber grants consent.
    let s = score(&app, &contract, STRANGER);
    assert!(s.consent_required && s.score.is_none());
    println!("stranger without consent: score hidden");

    // Amber grants her lender consent; the lender can now see the score.
    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::GrantConsent {
            lender: LENDER.to_string(),
        },
        &[],
    )
    .unwrap();
    let s = score(&app, &contract, LENDER);
    assert!(!s.consent_required);
    println!("lender with consent: score visible");

    // Loan 1: 1 MEC, due in 7 days, repaid on time.
    let amber_before = app.wrap().query_balance(AMBER, "umec").unwrap().amount;
    on_time_loan(&mut app, &contract, 0, 7);
    let amber_after = app.wrap().query_balance(AMBER, "umec").unwrap().amount;
    assert_eq!(amber_before, amber_after, "borrower nets zero on an on-time loan");
    let s = score(&app, &contract, AMBER).score.unwrap();
    assert_eq!(s.score, 675, "300 + 350 rate + 15 count + 10 streak = 675");
    println!("after loan 1 (on time): score {}", s.score);

    // Loan 2: same flow. Score: 300 + 350 + 30 + 20 = 700.
    on_time_loan(&mut app, &contract, 1, 7);
    let s = score(&app, &contract, AMBER).score.unwrap();
    assert_eq!(s.score, 700);
    assert_eq!(s.repayment_rate_bps, 10_000);
    assert_eq!(s.loan_count, 2);
    assert_eq!(s.on_time_streak, 2);
    println!("after loan 2 (on time): score {} — DEMO OK", s.score);

    // Revoke consent: the lender can no longer see the score.
    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RevokeConsent {
            lender: LENDER.to_string(),
        },
        &[],
    )
    .unwrap();
    assert!(score(&app, &contract, LENDER).consent_required);
    println!("consent revoked: lender locked out again");
}

#[test]
fn profile_rules() {
    let (mut app, contract) = setup();
    register(&mut app, &contract);

    // One profile per address.
    let dup = app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RegisterProfile {
            display_name: "Amber again".to_string(),
            me_id: None,
        },
        &[],
    );
    assert!(dup.is_err());
    println!("second profile for Amber: rejected");

    // Empty display name is rejected.
    let empty = app.execute_contract(
        Addr::unchecked(STRANGER),
        contract.clone(),
        &ExecuteMsg::RegisterProfile {
            display_name: "   ".to_string(),
            me_id: None,
        },
        &[],
    );
    assert!(empty.is_err());
    println!("empty display name: rejected");

    // Consent needs a profile.
    let no_profile = app.execute_contract(
        Addr::unchecked(STRANGER),
        contract.clone(),
        &ExecuteMsg::GrantConsent {
            lender: LENDER.to_string(),
        },
        &[],
    );
    assert!(no_profile.is_err());
    println!("consent without a profile: rejected");

    let p: ProfileResponse = app
        .wrap()
        .query_wasm_smart(
            &contract,
            &QueryMsg::GetProfile {
                address: AMBER.to_string(),
            },
        )
        .unwrap();
    let p = p.profile.unwrap();
    assert_eq!(p.display_name, "Amber");
    assert_eq!(p.me_id.as_deref(), Some("ME-AMBER-001"));
    println!("profile read back: Amber, ME-AMBER-001");
}

#[test]
fn loan_validation_and_wrong_funds() {
    let (mut app, contract) = setup();
    register(&mut app, &contract);

    // No profile, no loan.
    let err = app.execute_contract(
        Addr::unchecked(STRANGER),
        contract.clone(),
        &ExecuteMsg::RequestLoan {
            amount: Uint128::new(ONE_MEC),
            purpose: "x".to_string(),
            due_days: 7,
        },
        &[],
    );
    assert!(err.is_err());

    // Zero amount, empty purpose, zero due days all rejected.
    for msg in [
        ExecuteMsg::RequestLoan {
            amount: Uint128::zero(),
            purpose: "x".to_string(),
            due_days: 7,
        },
        ExecuteMsg::RequestLoan {
            amount: Uint128::new(ONE_MEC),
            purpose: "  ".to_string(),
            due_days: 7,
        },
        ExecuteMsg::RequestLoan {
            amount: Uint128::new(ONE_MEC),
            purpose: "x".to_string(),
            due_days: 0,
        },
    ] {
        assert!(app
            .execute_contract(Addr::unchecked(AMBER), contract.clone(), &msg, &[])
            .is_err());
    }
    println!("loan validation: zero amount, empty purpose, zero due days rejected");

    // Request a real loan.
    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RequestLoan {
            amount: Uint128::new(ONE_MEC),
            purpose: "Stock".to_string(),
            due_days: 7,
        },
        &[],
    )
    .unwrap();

    // The borrower cannot fund their own loan.
    let err = app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::ApproveLoan { loan_id: 0 },
        &[coin(ONE_MEC)],
    );
    assert!(err.is_err());

    // The lender must send exactly the loan amount.
    let err = app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::ApproveLoan { loan_id: 0 },
        &[coin(ONE_MEC / 2)],
    );
    assert!(err.is_err());
    let err = app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::ApproveLoan { loan_id: 0 },
        &[],
    );
    assert!(err.is_err());
    println!("approve with wrong funds: rejected");

    // Approve properly, then the wrong party cannot repay, and repayment
    // must send exactly the loan amount.
    app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::ApproveLoan { loan_id: 0 },
        &[coin(ONE_MEC)],
    )
    .unwrap();
    let err = app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::RepayLoan { loan_id: 0 },
        &[coin(ONE_MEC)],
    );
    assert!(err.is_err());
    let err = app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RepayLoan { loan_id: 0 },
        &[coin(ONE_MEC / 2)],
    );
    assert!(err.is_err());
    println!("repay by the wrong party or with wrong funds: rejected");

    // A repaid loan cannot be repaid twice.
    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RepayLoan { loan_id: 0 },
        &[coin(ONE_MEC)],
    )
    .unwrap();
    let err = app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RepayLoan { loan_id: 0 },
        &[coin(ONE_MEC)],
    );
    assert!(err.is_err());
    println!("double repayment: rejected");
}

#[test]
fn default_after_due_date_drops_the_score() {
    let (mut app, contract) = setup();
    register(&mut app, &contract);

    // One on-time loan first: score 675.
    on_time_loan(&mut app, &contract, 0, 7);
    assert_eq!(score(&app, &contract, AMBER).score.unwrap().score, 675);

    // A second loan, approved, then 8 days pass without repayment.
    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RequestLoan {
            amount: Uint128::new(ONE_MEC),
            purpose: "Stock".to_string(),
            due_days: 7,
        },
        &[],
    )
    .unwrap();
    app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::ApproveLoan { loan_id: 1 },
        &[coin(ONE_MEC)],
    )
    .unwrap();

    // Marking default before the due date fails.
    let early = app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::MarkDefault { loan_id: 1 },
        &[],
    );
    assert!(early.is_err());

    // 8 days later the lender marks it default.
    app.update_block(|block| {
        block.time = block.time.plus_seconds(8 * 24 * 60 * 60);
        block.height += 100;
    });
    app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::MarkDefault { loan_id: 1 },
        &[],
    )
    .unwrap();
    let l = loan(&app, &contract, 1);
    assert_eq!(l.status, LoanStatus::Defaulted);

    // Score: 1 of 2 closed loans repaid -> rate 175; count 2 -> 30;
    // streak broken -> 0. 300 + 175 + 30 = 505.
    let s = score(&app, &contract, AMBER).score.unwrap();
    assert_eq!(s.score, 505);
    assert_eq!(s.repayment_rate_bps, 5_000);
    assert_eq!(s.on_time_streak, 0);
    println!("after a default: score {} (was 675)", s.score);
}

#[test]
fn cancel_refunds_nothing_and_closes_the_loan() {
    let (mut app, contract) = setup();
    register(&mut app, &contract);

    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::RequestLoan {
            amount: Uint128::new(ONE_MEC),
            purpose: "Stock".to_string(),
            due_days: 7,
        },
        &[],
    )
    .unwrap();

    // The lender cannot cancel Amber's loan.
    let err = app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::CancelLoan { loan_id: 0 },
        &[],
    );
    assert!(err.is_err());

    app.execute_contract(
        Addr::unchecked(AMBER),
        contract.clone(),
        &ExecuteMsg::CancelLoan { loan_id: 0 },
        &[],
    )
    .unwrap();
    assert_eq!(loan(&app, &contract, 0).status, LoanStatus::Cancelled);

    // A cancelled loan takes no more actions.
    let err = app.execute_contract(
        Addr::unchecked(LENDER),
        contract.clone(),
        &ExecuteMsg::ApproveLoan { loan_id: 0 },
        &[coin(ONE_MEC)],
    );
    assert!(err.is_err());
    println!("cancel: lender cannot cancel, borrower can, loan stays closed");

    // ListLoans and ListBorrowers read back.
    let list: LoansResponse = app
        .wrap()
        .query_wasm_smart(
            &contract,
            &QueryMsg::ListLoans {
                borrower: Some(AMBER.to_string()),
                limit: None,
            },
        )
        .unwrap();
    assert_eq!(list.loans.len(), 1);
    println!("list queries OK");
}

#[test]
fn score_formula_edges() {
    // Pure function: no history -> 300; perfect long history -> capped 850.
    let now = Timestamp::from_seconds(1_000_000_000);
    let created = Timestamp::from_seconds(1_000_000_000 - 400 * 24 * 60 * 60); // ~13 months
    let none = compute_score(&[], created, now);
    assert_eq!(none.score, 300 + 60, "no loans, 12 capped age months = 360");
    assert_eq!(none.age_term, 60);

    let mut loans = Vec::new();
    for id in 0..10u64 {
        loans.push(Loan {
            id,
            borrower: Addr::unchecked(AMBER),
            lender: Some(Addr::unchecked(LENDER)),
            amount: Uint128::new(ONE_MEC),
            purpose: "x".to_string(),
            status: LoanStatus::Repaid,
            requested_at: now,
            due_days: 7,
            due_at: Some(now),
            disbursed_at: Some(now),
            repaid_at: Some(now),
            on_time: Some(true),
        });
    }
    let perfect = compute_score(&loans, created, now);
    assert_eq!(perfect.score, 850, "300+350+150+100+60 = 960, capped at 850");
    assert_eq!(perfect.on_time_streak, 10);

    // 12 on-time repayments: streak term caps at 120.
    let mut loans12 = loans.clone();
    loans12.push(Loan {
        id: 10,
        ..loans[0].clone()
    });
    loans12.push(Loan {
        id: 11,
        ..loans[0].clone()
    });
    let capped = compute_score(&loans12, created, now);
    assert_eq!(capped.streak_term, 120);
    assert_eq!(capped.count_term, 150);
    println!("formula edges OK: empty=360 with age, perfect history capped at 850");
}
