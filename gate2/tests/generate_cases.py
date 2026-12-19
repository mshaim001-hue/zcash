"""Build local verification fixtures from the team's own valid proof bundle."""
from copy import deepcopy
import json
from pathlib import Path
import sys

source, output = map(Path, sys.argv[1:3])
bundle = json.loads(source.read_text())
output.mkdir(parents=True, exist_ok=True)
ck = lambda b: b["checkpoints"][0]
note = lambda b: ck(b)["submission"]["orchard"][0]
def flip_hex(s):
    return ("1" if s[0] == "0" else "0") + s[1:]

def save(name, b):
    (output / f"{name}.json").write_text(json.dumps(b))

def case(name, modify):
    b = deepcopy(bundle)
    modify(b)
    save(name, b)

save("valid", bundle)
case("wrong-network", lambda b: b.update(network="testnet"))
case("wrong-pool", lambda b: b.update(pool="sapling"))
case("wrong-height", lambda b: ck(b).update(height=108))
case("wrong-block", lambda b: ck(b).update(block_hash="0" * 64))
case("wrong-commitment", lambda b: ck(b).update(commitment_root="0" * 64))
case("wrong-nullifier-root", lambda b: ck(b).update(nullifier_gap_root="0" * 64))
case("duplicate-note", lambda b: ck(b)["submission"]["orchard"].append(deepcopy(note(b))))
case("tampered-signature", lambda b: note(b).update(spend_auth_sig=flip_hex(note(b)["spend_auth_sig"])))
case("tampered-proof", lambda b: note(b).update(zkproof=flip_hex(note(b)["zkproof"])))
case("missing-checkpoint", lambda b: b["checkpoints"].pop())
case("wrong-statement", lambda b: b.update(statement="minimum_balance"))
case("cross-height-replay", lambda b: b["checkpoints"][1].update(submission=deepcopy(ck(b)["submission"])))
case("unknown-field", lambda b: b.update(minimum_balance=1))
(output / "duplicate-key.json").write_text('{"network":"mainnet",' + json.dumps(bundle)[1:])
(output / "oversized.json").write_bytes(b" " * (512 * 1024 + 1))
