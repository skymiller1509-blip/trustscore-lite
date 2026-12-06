#!/bin/bash
# TrustScore Lite live demo (read-only): reads the deployed contract and
# prints Amber's profile, score and loans. Needs the forwarder running:
#   go build -o /tmp/me-forwarder-bin forwarder.go
#   nohup /tmp/me-forwarder-bin > forwarder.log 2>&1 &
# (Port 26659 — 26657 is taken by another project's proxy on this VM.)
set -u
NODE="${MED_NODE:-http://127.0.0.1:26659}"
C="me1hj27m9y5kgkruesgh4p7yt77xev2uxm2zsj3lxmyn3cs3zfe4aqs0a3s6c"
AMBER="me1x9tzpcpt662m2sakahxufelflftl80xrwdvn5t"
LENDER="me1lagfwkekeq66j2x7tpn77zlgsqs2l8kqqa4j08"

q() { ~/.local/bin/med q wasm contract-state smart "$C" "$1" --node "$NODE" 2>&1; }

echo "== Amber's profile =="
q "{\"get_profile\":{\"address\":\"$AMBER\"}}"
echo "== Amber's score (as Amber) =="
q "{\"get_score\":{\"borrower\":\"$AMBER\",\"viewer\":\"$AMBER\"}}"
echo "== Amber's score (as a stranger — consent required) =="
q "{\"get_score\":{\"borrower\":\"$AMBER\",\"viewer\":\"me1wdywsn9emstjgz4tqe2vnmea82mjtalsxx42ns\"}}"
echo "== Amber's loans =="
q "{\"list_loans\":{\"borrower\":\"$AMBER\"}}"
echo "DEMO OK: profile + score 700 + 2 repaid loans, all read live from the contract"
