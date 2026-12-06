#!/bin/bash
# TrustScore Lite on-chain demo: Amber borrows twice, repays on time twice.
# Borrower = deployer (cargo-deploy, me1x9tzpcpt662m2sakahxufelflftl80xrwdvn5t).
# Lender  = trust-lender (me1lagfwkekeq66j2x7tpn77zlgsqs2l8kqqa4j08).
# Each step sleeps so the account sequence advances (sync broadcast).
set -u
NODE="http://127.0.0.1:26659"
CHAIN="mechain_400-1"
C="me1hj27m9y5kgkruesgh4p7yt77xev2uxm2zsj3lxmyn3cs3zfe4aqs0a3s6c"
DEPLOYER="me1x9tzpcpt662m2sakahxufelflftl80xrwdvn5t"
LENDER="me1lagfwkekeq66j2x7tpn77zlgsqs2l8kqqa4j08"

ex() { # $1=label $2=from $3=json $4=funds
  echo "== $1 =="
  if [ -n "${4:-}" ]; then
    ~/.local/bin/med tx wasm execute "$C" "$3" --from "$2" --keyring-backend test \
      --node "$NODE" --chain-id "$CHAIN" --fees 10000umec --gas auto -y --amount "$4" 2>&1 | grep -E 'txhash|code:' | head -3
  else
    ~/.local/bin/med tx wasm execute "$C" "$3" --from "$2" --keyring-backend test \
      --node "$NODE" --chain-id "$CHAIN" --fees 10000umec --gas auto -y 2>&1 | grep -E 'txhash|code:' | head -3
  fi
  sleep 6
}

ex "1. Amber registers a profile" cargo-deploy '{"register_profile":{"display_name":"Amber","me_id":"ME-AMBER-001"}}'
ex "2. Amber grants her lender consent" cargo-deploy "{\"grant_consent\":{\"lender\":\"$LENDER\"}}"
ex "3. Amber requests loan 0 (1 MEC, 7 days)" cargo-deploy '{"request_loan":{"amount":"1000000","purpose":"Market stall stock","due_days":7}}'
ex "4. Lender approves loan 0 (sends 1 MEC, disbursed to Amber)" trust-lender '{"approve_loan":{"loan_id":0}}' "1000000umec"
ex "5. Amber repays loan 0 on time (sends 1 MEC back)" cargo-deploy '{"repay_loan":{"loan_id":0}}' "1000000umec"
ex "6. Amber requests loan 1 (1 MEC, 7 days)" cargo-deploy '{"request_loan":{"amount":"1000000","purpose":"Market stall stock","due_days":7}}'
ex "7. Lender approves loan 1" trust-lender '{"approve_loan":{"loan_id":1}}' "1000000umec"
ex "8. Amber repays loan 1 on time" cargo-deploy '{"repay_loan":{"loan_id":1}}' "1000000umec"

echo "== queries =="
echo "-- GetScore as Amber --"
~/.local/bin/med q wasm contract-state smart "$C" "{\"get_score\":{\"borrower\":\"$DEPLOYER\",\"viewer\":\"$DEPLOYER\"}}" --node "$NODE" 2>&1
echo "-- GetScore as a stranger (no consent) --"
~/.local/bin/med q wasm contract-state smart "$C" "{\"get_score\":{\"borrower\":\"$DEPLOYER\",\"viewer\":\"me1wdywsn9emstjgz4tqe2vnmea82mjtalsxx42ns\"}}" --node "$NODE" 2>&1
echo "-- GetProfile --"
~/.local/bin/med q wasm contract-state smart "$C" "{\"get_profile\":{\"address\":\"$DEPLOYER\"}}" --node "$NODE" 2>&1
echo "-- ListLoans --"
~/.local/bin/med q wasm contract-state smart "$C" '{"list_loans":{}}' --node "$NODE" 2>&1
echo "-- Balances: Amber(deployer) / lender --"
~/.local/bin/med q bank balances "$DEPLOYER" --node "$NODE" 2>&1 | head -4
~/.local/bin/med q bank balances "$LENDER" --node "$NODE" 2>&1 | head -4
echo "DONE"
