# TrustScore Lite — MetaEarth beta testnet deployment record

Deployed 2026-12-06 (WAT) by Mabel. Testnet only. Chain: beta testnet,
chain-id `mechain_400-1`. This is the HARBOR entry (replaces CargoChain,
which stays built but will NOT be submitted).

## Addresses

- Deployer / demo borrower (Amber): `me1x9tzpcpt662m2sakahxufelflftl80xrwdvn5t`
  (key `cargo-deploy` in the med keyring, keyring-backend test; mnemonic in
  `../cargo-chain/keys/deployer-mnemonic.txt`, mode 600, never publish)
- Demo lender: `me1lagfwkekeq66j2x7tpn77zlgsqs2l8kqqa4j08` (key `trust-lender`,
  mnemonic in `keys/lender-mnemonic.txt`, mode 600, never publish; funded
  with 5 MEC of test funds from the deployer for the demo)
- Code ID: **71**
- Contract: `me1hj27m9y5kgkruesgh4p7yt77xev2uxm2zsj3lxmyn3cs3zfe4aqs0a3s6c`
- Data hash: `E16F91F7AEFC6C41613EB1CF75B591C1E7AF907DCA7430921C81CF712B9DF44B`

## Transactions (all code 0)

| What | Tx hash |
|---|---|
| Fund lender (5 MEC) | 53CFE35225C5765325C0349430360B54BE5705998BAA78FFF396D873523A604E |
| Store code (code 71) | A5B5EFBC61F9A968E57667081059A81380C924746ACB1F60DAB715BF060D7010 |
| Instantiate | 127C549A5E3682B31D59C90F27BF90C5E1D4DDAA735BF8740A326A605CBE1F68 |
| 1. Amber registers profile | 20D707A73AF1069284ABCAF0AADAB74D82198C4DE7E7D692A873DE70A195E000 |
| 2. Amber grants lender consent | C564077D142E52EF94B7780B141A14DACA2BCA749E0539FB4AE593352463D2C4 |
| 3. Amber requests loan 0 (1 MEC, 7 days) | 950E66F63970408B155530FBD0BE7A7A61D34D77282A78FE3F797BC4AED49424 |
| 4. Lender approves loan 0 (1 MEC disbursed) | 999F3603CED3D068234206B0A9D094B4C5B1BDF69BADEBA20E18F973AA7FCFB8 |
| 5. Amber repays loan 0 on time | 9C743332DBEBC10D2BDEB6E9F27190BC68851713ECD26009422EDCFB36C4D192 |
| 6. Amber requests loan 1 (1 MEC, 7 days) | C1357A723D10A3C187A9AF866EF678D4AC7A353AFE20F7BBFCF632620972C74E |
| 7. Lender approves loan 1 | 09258C5C61242F1A4B7FC2DA85B4B938FD4BC58BA506158E8A524CDE869E72A9 |
| 8. Amber repays loan 1 on time | 5E3988D1523B50211933572D7E636F91D6BA6A4A305708F6F9D66C58268FBFB7 |

Store: gas used 9,846,382 / wanted 12,895,483. Fee charged 20 MEC (the
fixed `--fees 20000000umec`; a first attempt with 100 MEC failed with
code 5 because the deployer held only ~94.9 MEC after funding the
lender — the 100 MEC figure from CargoChain was a generous fixed fee,
not the chain minimum). All other txs: 10,000 umec each.

## On-chain verification (2026-12-06, via med)

- `get_score` as Amber: score **700** — repayment_rate 10000 bps
  (rate term 350), loan_count 2 (count term 30), on-time streak 2
  (streak term 20), account age 0 months (age term 0).
  300 + 350 + 30 + 20 + 0 = 700.
- `get_score` as a stranger: `consent_required: true`, score null.
- `get_profile`: Amber, ME ID label `ME-AMBER-001`, created on-chain.
- `list_loans`: loans 0 and 1, both `repaid`, `on_time: true`,
  1,000,000 umec each, lender `me1lagfw...`.
- Balances after the demo: Amber 74,908,000 umec, lender 4,980,000 umec
  (5,000,000 minus two 10,000 fees — the 1 MEC principal round-tripped
  exactly), contract balance empty (it holds no loan principal).

## Demo flow

Amber (market-stall borrower, ME ID label ME-AMBER-001) registers a
profile, grants her lender consent, requests a 1 MEC loan due in 7 days,
the lender funds it (disbursed to Amber on-chain), Amber repays on time.
Same again for a second loan. Her score goes 300 -> 675 -> 700.

## Explorer links

Explorer is a JS app; the transaction page shell returns HTTP 200 at
`https://www.explorer-testnet.me/transactions/<txhash>` (content renders
client-side, not confirmed via fetch). Contract page:
`https://www.explorer-testnet.me` (Smart Contract section).

## How it was deployed (notes)

- Same toolchain as CargoChain: `med` v2.0.18 at `~/.local/bin/med`,
  Rust 1.89.0 + nightly with `-Z build-std=std` +
  `-Z build-std-features=compiler-builtins-mem` and
  `RUSTFLAGS="-C target-cpu=mvp -C link-arg=--allow-undefined"`
  (wasmd v0.43 Gatekeeper rejects bulk-memory WASM ops).
- Go 1.25.4 was NOT on this VM image (it was on the CargoChain VM);
  downloaded from go.dev to `~/.local/go-dist/go` to build the forwarder.
- The forwarder runs on **127.0.0.1:26659** (a copy in this folder,
  `forwarder.go`) because port 26657 is taken by another project's proxy
  (gnoproxy). Run with `MED_NODE=http://127.0.0.1:26659`.
  Build: `go build -o /tmp/me-forwarder-bin forwarder.go`, then
  `nohup /tmp/me-forwarder-bin > forwarder.log 2>&1 &` from this folder.
- Unit/integration tests: 6/6 pass (`cargo test`).
- `demo-onchain.sh` replays the 8 demo transactions; `demo.sh` reads the
  live contract back and prints Amber's profile, score and loans.

## Honest limits

- ME ID is a borrower-supplied label on the profile (`ME-AMBER-001`);
  it is NOT verified by this contract. Real ME ID sign-in needs ME Open
  Platform registration (AppID + ME Pass authorization API) and is not
  wired into this demo. The contract's identity anchor is the address.
- The consent gate is enforced by the `get_score` query API. Raw chain
  state is public, as with all CosmWasm data — a reader querying raw
  storage can recompute the score. The README says this plainly.
- Loan amounts are test MEC on the beta testnet, no real value. No
  interest is charged in v1; repayment equals principal.
