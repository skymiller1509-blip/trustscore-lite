use cosmwasm_std::StdError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ContractError {
    #[error("{0}")]
    Std(#[from] StdError),

    #[error("Profile already exists for this address")]
    ProfileAlreadyExists {},

    #[error("No profile for address {address}")]
    ProfileNotFound { address: String },

    #[error("Display name must not be empty")]
    EmptyDisplayName {},

    #[error("Loan {loan_id} not found")]
    LoanNotFound { loan_id: u64 },

    #[error("Loan amount must be greater than zero")]
    ZeroAmount {},

    #[error("Loan purpose must not be empty")]
    EmptyPurpose {},

    #[error("Due days must be greater than zero")]
    ZeroDueDays {},

    #[error("Loan {loan_id} is not open (status: {status})")]
    LoanNotOpen { loan_id: u64, status: String },

    #[error("Only the borrower may do that")]
    NotBorrower {},

    #[error("Only the lender may do that")]
    NotLender {},

    #[error("Lender cannot fund their own loan")]
    LenderIsBorrower {},

    #[error("Approval must send exactly the loan amount ({expected} {denom})")]
    WrongFunds { expected: String, denom: String },

    #[error("Repayment must send exactly the loan amount ({expected} {denom})")]
    WrongRepayment { expected: String, denom: String },

    #[error("Loan is not due yet; it can only be marked default after the due date")]
    NotYetDue {},

    #[error("Cannot migrate from a different contract")]
    InvalidContract {},

    #[error("Cannot migrate from version {current}")]
    InvalidMigrationVersion { current: String },
}
