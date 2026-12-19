use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    thread,
    time::{Duration, Instant},
};

const MAX_BYTES: u64 = 512 * 1024;
const MAX_NOTES: usize = 16;
const PHASE_TIMEOUT: Duration = Duration::from_secs(20);
const TRUSTED: [(u64, &str, &str); 2] = [
    (
        107,
        include_str!("../../regtest/fixtures/107/config.json"),
        include_str!("../../regtest/fixtures/107/message.txt"),
    ),
    (
        109,
        include_str!("../../regtest/fixtures/109/config.json"),
        include_str!("../../regtest/fixtures/109/message.txt"),
    ),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    version: u32,
    network: String,
    pool: String,
    statement: String,
    checkpoints: Vec<Checkpoint>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    height: u64,
    block_hash: String,
    commitment_root: String,
    nullifier_gap_root: String,
    submission: Submission,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    sapling: Vec<serde::de::IgnoredAny>,
    orchard: Vec<Note>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Note {
    zkproof: String,
    rk: String,
    cv: String,
    airdrop_nullifier: String,
    spend_auth_sig: String,
}

struct Failure {
    code: &'static str,
    height: Option<u64>,
    system: bool,
}
fn reject(code: &'static str, height: Option<u64>) -> Failure {
    Failure {
        code,
        height,
        system: false,
    }
}
fn system(code: &'static str) -> Failure {
    Failure {
        code,
        height: None,
        system: true,
    }
}
fn hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn read_bundle(path: &Path) -> Result<Bundle, Failure> {
    let file = fs::File::open(path).map_err(|_| system("INPUT_IO"))?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| system("INPUT_IO"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(reject("INPUT_TOO_LARGE", None));
    }
    serde_json::from_slice(&bytes).map_err(|_| reject("INVALID_BUNDLE_JSON", None))
}

fn validate(bundle: &Bundle) -> Result<(), Failure> {
    if bundle.version != 1 {
        return Err(reject("UNSUPPORTED_VERSION", None));
    }
    if bundle.network != "regtest" {
        return Err(reject("WRONG_NETWORK", None));
    }
    if bundle.pool != "orchard" {
        return Err(reject("WRONG_POOL", None));
    }
    if bundle.statement != "ownership_and_unspentness" {
        return Err(reject("WRONG_STATEMENT", None));
    }
    if bundle.checkpoints.len() != TRUSTED.len() {
        return Err(reject("WRONG_CHECKPOINT_COUNT", None));
    }
    for (checkpoint, (height, config, message)) in bundle.checkpoints.iter().zip(TRUSTED) {
        let h = Some(checkpoint.height);
        if checkpoint.height != height {
            return Err(reject("WRONG_HEIGHT", h));
        }
        let root_cfg: Value =
            serde_json::from_str(config).map_err(|_| system("INVALID_TRUST_STORE"))?;
        let block = message
            .lines()
            .find_map(|line| line.strip_prefix("block_hash="))
            .ok_or_else(|| system("INVALID_TRUST_STORE"))?;
        if checkpoint.block_hash != block
            || root_cfg["orchard"]["note_commitment_root"].as_str()
                != Some(&checkpoint.commitment_root)
            || root_cfg["orchard"]["nullifier_gap_root"].as_str()
                != Some(&checkpoint.nullifier_gap_root)
        {
            return Err(reject("WRONG_SNAPSHOT", h));
        }
        let s = &checkpoint.submission;
        if !s.sapling.is_empty() {
            return Err(reject("WRONG_POOL", h));
        }
        if s.orchard.is_empty() || s.orchard.len() > MAX_NOTES {
            return Err(reject("INVALID_NOTE_COUNT", h));
        }
        let mut ids = HashSet::with_capacity(s.orchard.len());
        for note in &s.orchard {
            if !hex(&note.airdrop_nullifier, 64)
                || !hex(&note.rk, 64)
                || !hex(&note.cv, 64)
                || !hex(&note.spend_auth_sig, 128)
                || !hex(&note.zkproof, 14656)
            {
                return Err(reject("MALFORMED_NOTE", h));
            }
            if !ids.insert(&note.airdrop_nullifier) {
                return Err(reject("DUPLICATE_NOTE", h));
            }
        }
    }
    Ok(())
}

fn backend(zair: &Path, params: &Path, work: &Path, phase: &str) -> Result<bool, Failure> {
    let mut child = Command::new(zair);
    child
        .args(["verify", phase, "--config", "config.json"])
        .current_dir(work)
        .env_clear()
        .env("RUST_LOG", "error")
        .env("RAYON_NUM_THREADS", "2")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if phase == "proof" {
        child
            .args(["--proofs-in", "proofs.json", "--orchard-params"])
            .arg(params)
            .args(["--orchard-params-mode", "require"]);
    } else {
        child.args([
            "--message",
            "message.txt",
            "--submission-in",
            "submission.json",
        ]);
    }
    let mut child = child.spawn().map_err(|_| system("BACKEND_UNAVAILABLE"))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.code().is_some() => return Ok(status.success()),
            Ok(Some(_)) => return Err(system("BACKEND_EXIT")),
            Ok(None) if start.elapsed() < PHASE_TIMEOUT => thread::sleep(Duration::from_millis(10)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(system(if result.is_err() {
                    "BACKEND_EXIT"
                } else {
                    "BACKEND_TIMEOUT"
                }));
            }
        }
    }
}

fn verify(input: &Path, zair: &Path, params: &Path) -> Result<Value, Failure> {
    let bundle = read_bundle(input)?;
    validate(&bundle)?;
    let zair = fs::canonicalize(zair).map_err(|_| system("BACKEND_UNAVAILABLE"))?;
    let file = fs::File::open(params).map_err(|_| system("PARAMS_UNAVAILABLE"))?;
    if !file
        .metadata()
        .map_err(|_| system("PARAMS_UNAVAILABLE"))?
        .is_file()
    {
        return Err(system("PARAMS_UNAVAILABLE"));
    }
    let mut bytes = Vec::new();
    file.take(262213)
        .read_to_end(&mut bytes)
        .map_err(|_| system("PARAMS_UNAVAILABLE"))?;
    if bytes.len() != 262212
        || format!("{:x}", Sha256::digest(&bytes))
            != "1b97b06da453b9efb1ae18b9ba77c3d870f22dc72898297d5707e340c3f44865"
    {
        return Err(system("PARAMS_HASH_MISMATCH"));
    }
    let parameter_dir = tempfile::tempdir().map_err(|_| system("TEMP_IO"))?;
    let params = parameter_dir.path().join("orchard.params");
    fs::write(&params, bytes).map_err(|_| system("TEMP_IO"))?;

    let mut results = Vec::new();
    for (checkpoint, (height, config, message)) in bundle.checkpoints.iter().zip(TRUSTED) {
        let dir = tempfile::tempdir().map_err(|_| system("TEMP_IO"))?;
        let work = dir.path();
        fs::write(work.join("config.json"), config).map_err(|_| system("TEMP_IO"))?;
        fs::write(work.join("message.txt"), message).map_err(|_| system("TEMP_IO"))?;
        let submission = json!({"sapling": [], "orchard": checkpoint.submission.orchard});
        fs::write(work.join("submission.json"), submission.to_string())
            .map_err(|_| system("TEMP_IO"))?;
        let orchard_proofs: Vec<Value> = checkpoint.submission.orchard.iter().map(|n| {
            json!({"zkproof":n.zkproof,"rk":n.rk,"cv":n.cv,"airdrop_nullifier":n.airdrop_nullifier})
        }).collect();
        let proofs = json!({"sapling_proofs":[], "orchard_proofs":orchard_proofs});
        fs::write(work.join("proofs.json"), proofs.to_string()).map_err(|_| system("TEMP_IO"))?;
        if !backend(&zair, &params, work, "proof")? {
            return Err(reject("INVALID_PROOF_OR_BACKEND_ERROR", Some(height)));
        }
        if !backend(&zair, &params, work, "signature")? {
            return Err(reject("INVALID_SIGNATURE", Some(height)));
        }
        results.push(json!({"height":height, "verified_notes":checkpoint.submission.orchard.len(),
                            "block_hash":checkpoint.block_hash, "commitment_root":checkpoint.commitment_root,
                            "nullifier_gap_root":checkpoint.nullifier_gap_root}));
    }
    Ok(
        json!({"valid": true, "code":"VERIFIED", "network":"regtest", "pool":"orchard",
        "statement":"ownership_and_unspentness", "checkpoints":results}),
    )
}

fn main() -> ExitCode {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let result = match args.as_slice() {
        [input, zair, params] => verify(input, zair, params),
        _ => Err(system("USAGE_BUNDLE_ZAIR_ORCHARD_PARAMS")),
    };
    match result {
        Ok(ok) => {
            println!("{ok}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            println!(
                "{}",
                json!({"valid":false,"code":err.code,"height":err.height})
            );
            ExitCode::from(if err.system { 2 } else { 1 })
        }
    }
}
