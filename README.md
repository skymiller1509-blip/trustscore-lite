# TrustScore Lite

A portable, verifiable credit score built from ME ID and on-chain repayment history on ME Network.

Built for the MetaEarth HARBOR Hackathon 2026, On-chain Finance and Trading track.

- Team: Team Butterfly
- Team leader ME ID: [ME ID]
- Live demo: `demo/index.html` in this repo (static page; public hosting to come)
- Demo video: https://www.youtube.com/watch?v=9jNZD9GL2jA
- Contract address (ME Network): `me1hj27m9y5kgkruesgh4p7yt77xev2uxm2zsj3lxmyn3cs3zfe4aqs0a3s6c` (Code ID 71, beta testnet)

## The problem

Billions of people have no formal credit history. Small lenders can't verify their identity or track record, so good borrowers are refused or overcharged, and informal records never travel from one lender to the next.

## What it does

TrustScore Lite ties each borrower to a verified ME ID and records every loan, repayment, and late payment on ME Network. An open scoring formula turns that history into a score from 300 to 850 that lenders can check with the borrower's consent.

### Core features

- Sign in with ME ID: one person, one profile
- Request and approve small loans
- Loan agreements and repayments recorded by a smart contract on ME Network
- Transparent score from repayment rate, loan count, on-time streak, and account age
- Borrower-controlled consent for lenders to view the score
- Lender dashboard for active loans and repayment status

## How it uses ME Network

| Capability | How TrustScore Lite uses it |
| --- | --- |
| ME ID | Identity verification and sign-in (see honest limits: the demo records a borrower-supplied ME ID label; full ME ID sign-in needs ME Open Platform registration) |
| Smart contract | Stores loans, repayments, and score updates |
| On-chain records | Score inputs anyone can verify |
| Hub / Rollapp | Not used — a single contract on the ME Hub beta testnet |

## Scoring formula

    score = 300
          + repayment_rate * 350
          + min(loan_count, 10) * 15
          + min(on_time_streak, 12) * 10
          + min(account_age_months, 12) * 5
    capped at 850

Repayment rate is repaid loans divided by closed loans (repaid + defaulted). All terms are integer math in the contract (`compute_score`), so anyone can recompute a score from the loans on-chain. Demo borrower Amber: 300 + 350 (2 of 2 repaid) + 30 (2 loans) + 20 (streak of 2) + 0 (0 months) = 700.

## Tech stack

- Frontend: static HTML/CSS (demo page, `demo/index.html`); no JavaScript framework, no backend server
- Backend: none — the contract is the backend
- Smart contract: Rust, CosmWasm 1.5, cw-storage-plus 1.2
- ME integration: `med` CLI v2.0.18, ME Network beta testnet (chain-id `mechain_400-1`)

## Run it locally

### Prerequisites

- Rust 1.89.0 + nightly (nightly is only needed to build the WASM: the chain's wasmd Gatekeeper rejects bulk-memory ops)
- The `med` CLI (ME Hub binary, v2.0.18)
- Go (only to build the local RPC forwarder; the `med` client ignores the HTTPS proxy)
- A funded testnet key (test MEC from the ME faucet)

### Setup

    git clone https://github.com/skymiller1509-blip/trustscore-lite
    cd trustscore-lite
    cargo test            # 6 tests: full on-time flow, consent, validation, default, cancel, formula edges
    ./demo.sh             # reads the live contract: Amber's profile, score, loans
    # to deploy: see DEPLOYMENT.md (store -> instantiate -> demo-onchain.sh)

Open `demo/index.html` in a browser to see Amber's score, loans and consent demo.

## Test accounts

- Borrower: Amber, `me1x9tzpcpt662m2sakahxufelflftl80xrwdvn5t` (also the deployer; test key only)
- Lender: `me1lagfwkekeq66j2x7tpn77zlgsqs2l8kqqa4j08` (test key only, funded with 5 test MEC for the demo)

## On-chain run records

- Contract deployment (store code 71): https://www.explorer-testnet.me/transactions/A5B5EFBC61F9A968E57667081059A81380C924746ACB1F60DAB715BF060D7010
- Sample loan creation (loan 0, 1 MEC, 7 days): https://www.explorer-testnet.me/transactions/950E66F63970408B155530FBD0BE7A7A61D34D77282A78FE3F797BC4AED49424
- Sample repayment (loan 0, on time): https://www.explorer-testnet.me/transactions/9C743332DBEBC10D2BDEB6E9F27190BC68851713ECD26009422EDCFB36C4D192
- Full transaction list: see `DEPLOYMENT.md`

## Built during HARBOR

All code was written during the hackathon, on 6 Dec 2026.

Final commit: b956f20172644960696560995b2432b25142d8fb

## Honest limits

- ME ID is a borrower-supplied label on the profile (Amber's is `ME-AMBER-001`); it is NOT verified by this contract. Real ME ID sign-in needs ME Open Platform registration (AppID + ME Pass authorization API) and is not wired into this demo. The contract's identity anchor is the wallet address.
- The consent gate is enforced by the `get_score` query API. Raw chain state is public, as with all CosmWasm data — a reader querying raw storage can recompute the score.
- Loans are test MEC on the beta testnet, no real value. No interest is charged in v1; repayment equals principal.

## Roadmap

- Pilots with savings groups and microfinance lenders
- Optional mobile money signals, with consent
- Lender-defined risk rules on top of the shared score

## License

MIT
