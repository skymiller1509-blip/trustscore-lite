use cosmwasm_schema::{cw_serde, QueryResponses};
use cosmwasm_std::{Addr, Timestamp, Uint128};

/// One borrower profile. The address is the identity anchor on-chain.
/// `me_id` is a borrower-supplied ME ID label (e.g. "ME-123456"); it is
/// NOT verified by this contract. Real ME ID verification happens through
/// the ME Open Platform (ME Pass authorization API) and is not wired into
/// this demo — see the README honest limits.
#[cw_serde]
pub struct Profile {
    pub address: Addr,
    pub display_name: String,
    pub me_id: Option<String>,
    pub created_at: Timestamp,
}

/// A loan. Amounts are in umec (1 MEC = 1,000,000 umec). On approval the
/// lender's funds are disbursed to the borrower by the contract; on
/// repayment the borrower's funds are forwarded to the lender. The
/// contract never keeps loan principal after disbursement.
#[cw_serde]
pub struct Loan {
    pub id: u64,
    pub borrower: Addr,
    pub lender: Option<Addr>,
    pub amount: Uint128,
    pub purpose: String,
    pub status: LoanStatus,
    pub requested_at: Timestamp,
    /// Days from request until the loan is due. The due date is fixed at
    /// request time: requested_at + due_days.
    pub due_days: u64,
    pub due_at: Option<Timestamp>,
    pub disbursed_at: Option<Timestamp>,
    pub repaid_at: Option<Timestamp>,
    /// Was the repayment on or before the due date? Set on repayment.
    pub on_time: Option<bool>,
}

#[cw_serde]
pub enum LoanStatus {
    Requested,
    Approved,
    Repaid,
    Defaulted,
    Cancelled,
}

impl LoanStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            LoanStatus::Requested => "requested",
            LoanStatus::Approved => "approved",
            LoanStatus::Repaid => "repaid",
            LoanStatus::Defaulted => "defaulted",
            LoanStatus::Cancelled => "cancelled",
        }
    }
}

/// The score breakdown, so anyone can recompute the score from the
/// borrower's on-chain history.
#[cw_serde]
pub struct ScoreBreakdown {
    /// 300 + rate_term + count_term + streak_term + age_term, capped at 850.
    pub score: u32,
    /// Repaid / closed loans as basis points (0..10000).
    pub repayment_rate_bps: u32,
    /// Term from repayment rate: 0..350.
    pub rate_term: u32,
    /// All loans the borrower has taken (any status).
    pub loan_count: u32,
    /// Term from loan count: min(count, 10) * 15.
    pub count_term: u32,
    /// Consecutive on-time repayments, newest first.
    pub on_time_streak: u32,
    /// Term from streak: min(streak, 12) * 10.
    pub streak_term: u32,
    /// Whole months since the profile was created.
    pub account_age_months: u32,
    /// Term from age: min(age_months, 12) * 5.
    pub age_term: u32,
}

#[cw_serde]
pub struct InstantiateMsg {
    /// Optional admin address. Defaults to the sender.
    pub admin: Option<String>,
}

#[cw_serde]
pub enum ExecuteMsg {
    /// Create a profile for the sender. One profile per address.
    RegisterProfile {
        display_name: String,
        me_id: Option<String>,
    },
    /// Let a lender view this borrower's score. Only the borrower calls it.
    GrantConsent { lender: String },
    /// Take a lender's view access away. Only the borrower calls it.
    RevokeConsent { lender: String },
    /// Ask for a loan. The borrower must have a profile.
    RequestLoan {
        amount: Uint128,
        purpose: String,
        due_days: u64,
    },
    /// Fund a requested loan. The lender sends exactly the loan amount in
    /// umec with the call; the contract disburses it to the borrower.
    ApproveLoan { loan_id: u64 },
    /// Repay an approved loan. The borrower sends exactly the loan amount
    /// in umec with the call; the contract forwards it to the lender.
    RepayLoan { loan_id: u64 },
    /// Withdraw a loan request that was never approved. Borrower only.
    CancelLoan { loan_id: u64 },
    /// Mark an approved loan defaulted after its due date. Lender only.
    MarkDefault { loan_id: u64 },
}

#[cw_serde]
#[derive(QueryResponses)]
pub enum QueryMsg {
    /// A borrower's profile, if one exists.
    #[returns(ProfileResponse)]
    GetProfile { address: String },
    /// A borrower's score. Only the borrower or a lender they granted
    /// consent to sees the number; anyone else gets consent_required.
    /// (Raw chain state is public, as with all CosmWasm data; this gate
    /// is what the demo and the README's consent promise run on.)
    #[returns(ScoreResponse)]
    GetScore { borrower: String, viewer: String },
    /// One loan by id.
    #[returns(LoanResponse)]
    GetLoan { loan_id: u64 },
    /// Loans, newest first. Filter by borrower when given.
    #[returns(LoansResponse)]
    ListLoans {
        borrower: Option<String>,
        limit: Option<u32>,
    },
    /// All borrower addresses with profiles, in registration order.
    #[returns(BorrowersResponse)]
    ListBorrowers {},
}

#[cw_serde]
pub struct ProfileResponse {
    pub profile: Option<Profile>,
}

#[cw_serde]
pub struct ScoreResponse {
    pub borrower: Addr,
    pub score: Option<ScoreBreakdown>,
    pub consent_required: bool,
}

#[cw_serde]
pub struct LoanResponse {
    pub loan: Loan,
}

#[cw_serde]
pub struct LoansResponse {
    pub loans: Vec<Loan>,
}

#[cw_serde]
pub struct BorrowersResponse {
    pub borrowers: Vec<Addr>,
}

#[cw_serde]
pub struct MigrateMsg {}
