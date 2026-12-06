use cosmwasm_std::{
    entry_point, to_json_binary, BankMsg, Binary, Coin, Deps, DepsMut, Env, MessageInfo,
    Response, StdResult, Timestamp, Uint128,
};
use cw2::{get_contract_version, set_contract_version};

use crate::error::ContractError;
use crate::msg::{
    BorrowersResponse, ExecuteMsg, InstantiateMsg, Loan, LoanResponse, LoanStatus, LoansResponse,
    MigrateMsg, Profile, ProfileResponse, QueryMsg, ScoreBreakdown, ScoreResponse,
};
use crate::state::{
    BORROWER_IDS, CONFIG, CONSENTS, DENOM, LOANS, LOAN_SEQ, PROFILES, Config,
};

const CONTRACT_NAME: &str = env!("CARGO_PKG_NAME");
const CONTRACT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Score floor and ceiling from the TrustScore Lite formula.
const SCORE_BASE: u32 = 300;
const SCORE_CAP: u32 = 850;
/// A "month" of account age, in seconds (30 days).
const SECONDS_PER_MONTH: u64 = 30 * 24 * 60 * 60;

#[entry_point]
pub fn instantiate(
    deps: DepsMut,
    _env: Env,
    info: MessageInfo,
    msg: InstantiateMsg,
) -> Result<Response, ContractError> {
    let admin = match msg.admin {
        Some(addr) => deps.api.addr_validate(&addr)?,
        None => info.sender.clone(),
    };
    set_contract_version(deps.storage, CONTRACT_NAME, CONTRACT_VERSION)?;
    CONFIG.save(deps.storage, &Config { admin: admin.clone() })?;
    BORROWER_IDS.save(deps.storage, &Vec::new())?;
    LOAN_SEQ.save(deps.storage, &0u64)?;

    Ok(Response::new()
        .add_attribute("method", "instantiate")
        .add_attribute("admin", admin))
}

#[entry_point]
pub fn execute(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    msg: ExecuteMsg,
) -> Result<Response, ContractError> {
    match msg {
        ExecuteMsg::RegisterProfile { display_name, me_id } => {
            execute_register_profile(deps, env, info, display_name, me_id)
        }
        ExecuteMsg::GrantConsent { lender } => execute_set_consent(deps, info, lender, true),
        ExecuteMsg::RevokeConsent { lender } => execute_set_consent(deps, info, lender, false),
        ExecuteMsg::RequestLoan {
            amount,
            purpose,
            due_days,
        } => execute_request_loan(deps, env, info, amount, purpose, due_days),
        ExecuteMsg::ApproveLoan { loan_id } => execute_approve_loan(deps, env, info, loan_id),
        ExecuteMsg::RepayLoan { loan_id } => execute_repay_loan(deps, env, info, loan_id),
        ExecuteMsg::CancelLoan { loan_id } => execute_cancel_loan(deps, info, loan_id),
        ExecuteMsg::MarkDefault { loan_id } => execute_mark_default(deps, env, info, loan_id),
    }
}

fn execute_register_profile(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    display_name: String,
    me_id: Option<String>,
) -> Result<Response, ContractError> {
    let name = display_name.trim();
    if name.is_empty() {
        return Err(ContractError::EmptyDisplayName {});
    }
    if PROFILES.has(deps.storage, &info.sender) {
        return Err(ContractError::ProfileAlreadyExists {});
    }
    let profile = Profile {
        address: info.sender.clone(),
        display_name: name.to_string(),
        me_id: me_id.and_then(|m| {
            let m = m.trim().to_string();
            if m.is_empty() {
                None
            } else {
                Some(m)
            }
        }),
        created_at: env.block.time,
    };
    PROFILES.save(deps.storage, &info.sender, &profile)?;
    BORROWER_IDS.update(deps.storage, |mut ids| -> StdResult<_> {
        ids.push(info.sender.clone());
        Ok(ids)
    })?;
    Ok(Response::new()
        .add_attribute("method", "register_profile")
        .add_attribute("borrower", info.sender))
}

fn execute_set_consent(
    deps: DepsMut,
    info: MessageInfo,
    lender: String,
    granted: bool,
) -> Result<Response, ContractError> {
    let lender_addr = deps.api.addr_validate(&lender)?;
    if !PROFILES.has(deps.storage, &info.sender) {
        return Err(ContractError::ProfileNotFound {
            address: info.sender.to_string(),
        });
    }
    CONSENTS.save(deps.storage, (&info.sender, &lender_addr), &granted)?;
    Ok(Response::new()
        .add_attribute("method", if granted { "grant_consent" } else { "revoke_consent" })
        .add_attribute("borrower", info.sender)
        .add_attribute("lender", lender_addr))
}

fn execute_request_loan(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    amount: Uint128,
    purpose: String,
    due_days: u64,
) -> Result<Response, ContractError> {
    if amount.is_zero() {
        return Err(ContractError::ZeroAmount {});
    }
    if purpose.trim().is_empty() {
        return Err(ContractError::EmptyPurpose {});
    }
    if due_days == 0 {
        return Err(ContractError::ZeroDueDays {});
    }
    if !PROFILES.has(deps.storage, &info.sender) {
        return Err(ContractError::ProfileNotFound {
            address: info.sender.to_string(),
        });
    }
    let id = LOAN_SEQ.load(deps.storage)?;
    LOAN_SEQ.save(deps.storage, &(id + 1))?;
    let loan = Loan {
        id,
        borrower: info.sender.clone(),
        lender: None,
        amount,
        purpose: purpose.trim().to_string(),
        status: LoanStatus::Requested,
        requested_at: env.block.time,
        due_days,
        // The due date is fixed at request time so approval and repayment
        // both measure against the same deadline.
        due_at: Some(env.block.time.plus_seconds(due_days * 24 * 60 * 60)),
        disbursed_at: None,
        repaid_at: None,
        on_time: None,
    };
    LOANS.save(deps.storage, id, &loan)?;
    Ok(Response::new()
        .add_attribute("method", "request_loan")
        .add_attribute("loan_id", id.to_string())
        .add_attribute("borrower", info.sender)
        .add_attribute("amount", amount))
}

/// The one exact coin the contract expects for funding and repayment.
fn exact_amount(info: &MessageInfo, amount: Uint128) -> Result<(), ContractError> {
    let sent: Uint128 = info
        .funds
        .iter()
        .filter(|c| c.denom == DENOM)
        .map(|c| c.amount)
        .sum();
    if sent != amount || info.funds.iter().any(|c| c.denom != DENOM) {
        return Err(ContractError::WrongFunds {
            expected: amount.to_string(),
            denom: DENOM.to_string(),
        });
    }
    Ok(())
}

fn execute_approve_loan(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    loan_id: u64,
) -> Result<Response, ContractError> {
    let mut loan = LOANS
        .may_load(deps.storage, loan_id)?
        .ok_or(ContractError::LoanNotFound { loan_id })?;
    if !matches!(loan.status, LoanStatus::Requested) {
        return Err(ContractError::LoanNotOpen {
            loan_id,
            status: loan.status.as_str().to_string(),
        });
    }
    if info.sender == loan.borrower {
        return Err(ContractError::LenderIsBorrower {});
    }
    exact_amount(&info, loan.amount).map_err(|_| ContractError::WrongFunds {
        expected: loan.amount.to_string(),
        denom: DENOM.to_string(),
    })?;
    // Disburse to the borrower immediately; the contract holds nothing.
    let send = BankMsg::Send {
        to_address: loan.borrower.to_string(),
        amount: vec![Coin {
            denom: DENOM.to_string(),
            amount: loan.amount,
        }],
    };
    loan.lender = Some(info.sender.clone());
    loan.status = LoanStatus::Approved;
    loan.disbursed_at = Some(env.block.time);
    LOANS.save(deps.storage, loan_id, &loan)?;
    Ok(Response::new()
        .add_message(send)
        .add_attribute("method", "approve_loan")
        .add_attribute("loan_id", loan_id.to_string())
        .add_attribute("lender", info.sender)
        .add_attribute("borrower", loan.borrower))
}

fn execute_repay_loan(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    loan_id: u64,
) -> Result<Response, ContractError> {
    let mut loan = LOANS
        .may_load(deps.storage, loan_id)?
        .ok_or(ContractError::LoanNotFound { loan_id })?;
    if !matches!(loan.status, LoanStatus::Approved) {
        return Err(ContractError::LoanNotOpen {
            loan_id,
            status: loan.status.as_str().to_string(),
        });
    }
    if info.sender != loan.borrower {
        return Err(ContractError::NotBorrower {});
    }
    exact_amount(&info, loan.amount).map_err(|_| ContractError::WrongRepayment {
        expected: loan.amount.to_string(),
        denom: DENOM.to_string(),
    })?;
    let lender = loan.lender.clone().unwrap();
    let send = BankMsg::Send {
        to_address: lender.to_string(),
        amount: vec![Coin {
            denom: DENOM.to_string(),
            amount: loan.amount,
        }],
    };
    let on_time = match loan.due_at {
        Some(due) => env.block.time <= due,
        None => true,
    };
    loan.status = LoanStatus::Repaid;
    loan.repaid_at = Some(env.block.time);
    loan.on_time = Some(on_time);
    LOANS.save(deps.storage, loan_id, &loan)?;
    Ok(Response::new()
        .add_message(send)
        .add_attribute("method", "repay_loan")
        .add_attribute("loan_id", loan_id.to_string())
        .add_attribute("on_time", on_time.to_string()))
}

fn execute_cancel_loan(
    deps: DepsMut,
    info: MessageInfo,
    loan_id: u64,
) -> Result<Response, ContractError> {
    let mut loan = LOANS
        .may_load(deps.storage, loan_id)?
        .ok_or(ContractError::LoanNotFound { loan_id })?;
    if !matches!(loan.status, LoanStatus::Requested) {
        return Err(ContractError::LoanNotOpen {
            loan_id,
            status: loan.status.as_str().to_string(),
        });
    }
    if info.sender != loan.borrower {
        return Err(ContractError::NotBorrower {});
    }
    loan.status = LoanStatus::Cancelled;
    LOANS.save(deps.storage, loan_id, &loan)?;
    Ok(Response::new()
        .add_attribute("method", "cancel_loan")
        .add_attribute("loan_id", loan_id.to_string()))
}

fn execute_mark_default(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    loan_id: u64,
) -> Result<Response, ContractError> {
    let mut loan = LOANS
        .may_load(deps.storage, loan_id)?
        .ok_or(ContractError::LoanNotFound { loan_id })?;
    if !matches!(loan.status, LoanStatus::Approved) {
        return Err(ContractError::LoanNotOpen {
            loan_id,
            status: loan.status.as_str().to_string(),
        });
    }
    if Some(info.sender.clone()) != loan.lender {
        return Err(ContractError::NotLender {});
    }
    match loan.due_at {
        Some(due) if env.block.time > due => {}
        _ => return Err(ContractError::NotYetDue {}),
    }
    loan.status = LoanStatus::Defaulted;
    LOANS.save(deps.storage, loan_id, &loan)?;
    Ok(Response::new()
        .add_attribute("method", "mark_default")
        .add_attribute("loan_id", loan_id.to_string()))
}

/// The TrustScore formula, computed from a borrower's loans and profile.
/// score = 300 + repayment_rate*350 + min(loan_count,10)*15
///         + min(on_time_streak,12)*10 + min(account_age_months,12)*5,
/// capped at 850. All terms are integer; the repayment rate is computed
/// as repaid*350/closed so no floating point is needed.
pub fn compute_score(
    loans: &[Loan],
    profile_created_at: Timestamp,
    now: Timestamp,
) -> ScoreBreakdown {
    let closed: Vec<&Loan> = loans
        .iter()
        .filter(|l| matches!(l.status, LoanStatus::Repaid | LoanStatus::Defaulted))
        .collect();
    let repaid = closed
        .iter()
        .filter(|l| matches!(l.status, LoanStatus::Repaid))
        .count() as u32;
    let closed_count = closed.len() as u32;
    let rate_term = if closed_count == 0 {
        0
    } else {
        repaid * 350 / closed_count
    };
    let repayment_rate_bps = if closed_count == 0 {
        0
    } else {
        repaid * 10_000 / closed_count
    };
    let loan_count = loans.len() as u32;
    let count_term = loan_count.min(10) * 15;
    // On-time streak: consecutive on-time repayments, newest loan first.
    let mut streak = 0u32;
    let mut sorted: Vec<&Loan> = loans.iter().collect();
    sorted.sort_by_key(|l| std::cmp::Reverse(l.id));
    for loan in sorted {
        match loan.status {
            LoanStatus::Repaid if loan.on_time == Some(true) => streak += 1,
            LoanStatus::Repaid | LoanStatus::Defaulted => break,
            // Requested / approved / cancelled loans do not break the
            // streak: they are not repayments yet.
            _ => continue,
        }
    }
    let streak_term = streak.min(12) * 10;
    let age_secs = now.seconds().saturating_sub(profile_created_at.seconds());
    let age_months = (age_secs / SECONDS_PER_MONTH) as u32;
    let age_term = age_months.min(12) * 5;
    let raw = SCORE_BASE + rate_term + count_term + streak_term + age_term;
    ScoreBreakdown {
        score: raw.min(SCORE_CAP),
        repayment_rate_bps,
        rate_term,
        loan_count,
        count_term,
        on_time_streak: streak,
        streak_term,
        account_age_months: age_months,
        age_term,
    }
}

fn load_borrower_loans(deps: Deps, borrower: &cosmwasm_std::Addr) -> StdResult<Vec<Loan>> {
    let seq = LOAN_SEQ.load(deps.storage)?;
    let mut out = Vec::new();
    for id in 0..seq {
        if let Some(loan) = LOANS.may_load(deps.storage, id)? {
            if &loan.borrower == borrower {
                out.push(loan);
            }
        }
    }
    Ok(out)
}

#[entry_point]
pub fn query(deps: Deps, env: Env, msg: QueryMsg) -> StdResult<Binary> {
    match msg {
        QueryMsg::GetProfile { address } => {
            let addr = deps.api.addr_validate(&address)?;
            to_json_binary(&ProfileResponse {
                profile: PROFILES.may_load(deps.storage, &addr)?,
            })
        }
        QueryMsg::GetScore { borrower, viewer } => {
            let borrower_addr = deps.api.addr_validate(&borrower)?;
            let viewer_addr = deps.api.addr_validate(&viewer)?;
            let profile = PROFILES.may_load(deps.storage, &borrower_addr)?;
            let (score, consent_required) = match profile {
                None => (None, true),
                Some(p) => {
                    let allowed = viewer_addr == borrower_addr
                        || CONSENTS
                            .may_load(deps.storage, (&borrower_addr, &viewer_addr))?
                            .unwrap_or(false);
                    if allowed {
                        let loans = load_borrower_loans(deps, &borrower_addr)?;
                        (
                            Some(compute_score(&loans, p.created_at, env.block.time)),
                            false,
                        )
                    } else {
                        (None, true)
                    }
                }
            };
            to_json_binary(&ScoreResponse {
                borrower: borrower_addr,
                score,
                consent_required,
            })
        }
        QueryMsg::GetLoan { loan_id } => {
            let loan = LOANS
                .may_load(deps.storage, loan_id)?
                .ok_or_else(|| cosmwasm_std::StdError::not_found(format!("loan {loan_id}")))?;
            to_json_binary(&LoanResponse { loan })
        }
        QueryMsg::ListLoans { borrower, limit } => {
            let seq = LOAN_SEQ.load(deps.storage)?;
            let filter = match borrower {
                Some(b) => Some(deps.api.addr_validate(&b)?),
                None => None,
            };
            let lim = limit.unwrap_or(50).min(100) as usize;
            let mut loans = Vec::new();
            for id in (0..seq).rev() {
                if loans.len() >= lim {
                    break;
                }
                if let Some(loan) = LOANS.may_load(deps.storage, id)? {
                    if let Some(f) = &filter {
                        if &loan.borrower != f {
                            continue;
                        }
                    }
                    loans.push(loan);
                }
            }
            to_json_binary(&LoansResponse { loans })
        }
        QueryMsg::ListBorrowers {} => to_json_binary(&BorrowersResponse {
            borrowers: BORROWER_IDS.load(deps.storage)?,
        }),
    }
}

#[entry_point]
pub fn migrate(deps: DepsMut, _env: Env, msg: MigrateMsg) -> Result<Response, ContractError> {
    let _ = msg;
    let version = get_contract_version(deps.storage)?;
    if version.contract != CONTRACT_NAME {
        return Err(ContractError::InvalidContract {});
    }
    if version.version != CONTRACT_VERSION {
        return Err(ContractError::InvalidMigrationVersion {
            current: version.version,
        });
    }
    Ok(Response::new().add_attribute("method", "migrate"))
}
