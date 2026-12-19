use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header::CONTENT_TYPE, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use orchard::circuit::{OrchardCircuitVersion, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{io::Cursor, net::SocketAddr, sync::{Arc, OnceLock}, time::Duration};
use tokio::sync::Semaphore;
use tonic::{client::Grpc, codegen::http::uri::PathAndQuery, transport::{Channel, ClientTlsConfig, Endpoint}, Request};
use tonic_prost::ProstCodec;
use zcash_primitives::transaction::Transaction;
use zcash_protocol::consensus::BranchId;

const NODE_HOSTS: [&str; 2] = ["testnet.zec.rocks", "testnet.fastz.cash"];
const RPC_ROOT: &str = "/cash.z.wallet.sdk.rpc.CompactTxStreamer/";
const MAX_TX_BYTES: usize = 2_000_000;
const MIN_IRONWOOD_TESTNET: u64 = 4_134_000;
static IRONWOOD_KEY: OnceLock<VerifyingKey> = OnceLock::new();

mod light {
    // Minimal wire-compatible projections from the official lightwallet-protocol
    // .proto definitions. Unknown fields are decoded and ignored by prost.
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct TxFilter {
        #[prost(bytes = "vec", tag = "3")]
        pub hash: Vec<u8>,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct BlockId {
        #[prost(uint64, tag = "1")]
        pub height: u64,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct RawTx {
        #[prost(bytes = "vec", tag = "1")]
        pub data: Vec<u8>,
        #[prost(uint64, tag = "2")]
        pub height: u64,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct CompactBlock {
        #[prost(uint64, tag = "2")]
        pub height: u64,
        #[prost(bytes = "vec", tag = "3")]
        pub hash: Vec<u8>,
        #[prost(message, repeated, tag = "7")]
        pub transactions: Vec<CompactTx>,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct CompactTx {
        #[prost(bytes = "vec", tag = "2")]
        pub txid: Vec<u8>,
        #[prost(message, repeated, tag = "9")]
        pub ironwood: Vec<CompactAction>,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct CompactAction {
        #[prost(bytes = "vec", tag = "2")]
        pub commitment: Vec<u8>,
    }
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct TreeState {
        #[prost(string, tag = "1")]
        pub network: String,
        #[prost(uint64, tag = "2")]
        pub height: u64,
        #[prost(string, tag = "3")]
        pub hash: String,
    }
}

#[derive(Clone)]
struct App { slots: Arc<Semaphore> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim { txid: String, expected_height: u64 }

#[derive(Serialize, Debug)]
struct Failure {
    status: &'static str,
    code: &'static str,
    detail: String,
}
impl Failure {
    fn invalid(code: &'static str, detail: impl Into<String>) -> Self {
        Self { status: "rejected", code, detail: detail.into() }
    }
    fn unavailable(code: &'static str, detail: impl Into<String>) -> Self {
        Self { status: "inconclusive", code, detail: detail.into() }
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let status = if self.code == "busy" { StatusCode::TOO_MANY_REQUESTS }
        else if self.status == "rejected" { StatusCode::UNPROCESSABLE_ENTITY }
        else { StatusCode::SERVICE_UNAVAILABLE };
        (status, Json(self)).into_response()
    }
}

#[derive(Serialize)]
struct Success {
    status: &'static str,
    network: &'static str,
    txid: String,
    height: u64,
    block_hash: String,
    ironwood_actions: usize,
    raw_transaction_bytes: usize,
    nodes: [&'static str; 2],
    proof: &'static str,
    chain_evidence: &'static str,
}
struct Evidence {
    block_hash: Vec<u8>,
    ironwood_actions: usize,
}

fn claim_txid(s: &str) -> Result<Vec<u8>, Failure> {
    if s.len() != 64 || !s.bytes().all(|v| v.is_ascii_hexdigit()) {
        return Err(Failure::invalid("invalid_txid", "Enter a 64-character hexadecimal transaction ID."));
    }
    let mut v = hex::decode(s).map_err(|_| Failure::invalid("invalid_txid", "Malformed transaction ID."))?;
    // RPC uses protocol order; the input and display use the usual text order.
    v.reverse();
    Ok(v)
}
fn checked_height(h: u64) -> Result<(), Failure> {
    if !(MIN_IRONWOOD_TESTNET..=u32::MAX as u64).contains(&h) {
        return Err(Failure::invalid("invalid_height", "Enter an Ironwood-era Zcash Testnet block height."));
    }
    Ok(())
}
fn compare_heights(a: u64, b: u64, expected: u64) -> Result<(), Failure> {
    if a == 0 || b == 0 || a == u64::MAX || b == u64::MAX {
        return Err(Failure::invalid("not_confirmed", "The transaction is not confirmed on the active chain at both endpoints."));
    }
    if a != b {
        return Err(Failure::unavailable("height_disagreement", "The two endpoints disagree about the mined height."));
    }
    if a != expected {
        return Err(Failure::invalid("height_mismatch", format!("Both endpoints report block {a}; the claim specified {expected}.")));
    }
    Ok(())
}
async fn unary<I, O>(host: &'static str, method: &'static str, input: I) -> Result<O, tonic::Status>
where I: prost::Message + Default + Send + Sync + 'static,
      O: prost::Message + Default + Send + Sync + 'static {
    let bad_connection = |_: tonic::transport::Error| tonic::Status::unavailable("provider connection failed");
    let channel: Channel = Endpoint::from_shared(format!("https://{host}:443"))
        .map_err(bad_connection)?
        .tls_config(ClientTlsConfig::new().with_native_roots()).map_err(bad_connection)?
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(9))
        .connect().await.map_err(bad_connection)?;
    let mut client = Grpc::new(channel).max_decoding_message_size(3_000_000);
    client.ready().await.map_err(|_| tonic::Status::unavailable("provider not ready"))?;
    let path = format!("{RPC_ROOT}{method}").parse::<PathAndQuery>()
        .map_err(|_| tonic::Status::internal("invalid RPC path"))?;
    let mut request = Request::new(input);
    request.set_timeout(Duration::from_secs(8));
    client.unary(request, path, ProstCodec::<I,O>::default()).await.map(|r| r.into_inner())
}
fn providers_err(host: &str, err: tonic::Status) -> Failure {
    Failure::unavailable("provider_unavailable", format!("{host} could not corroborate the request ({:?}).", err.code()))
}
async fn locate(host: &'static str, id: Vec<u8>) -> Result<light::RawTx, tonic::Status> {
    unary(host, "GetTransaction", light::TxFilter { hash: id }).await
}
async fn inclusion(host: &'static str, height: u64, txid: &[u8]) -> Result<Evidence, Failure> {
    let get_block = unary::<_,light::CompactBlock>(host, "GetBlock", light::BlockId { height });
    let get_tree = unary::<_,light::TreeState>(host, "GetTreeState", light::BlockId { height });
    let (block, tree) = tokio::join!(get_block,get_tree);
    let block = block.map_err(|e| providers_err(host,e))?;
    let tree = tree.map_err(|e| providers_err(host,e))?;
    if !matches!(tree.network.as_str(), "test" | "testnet")
        || block.height != height || tree.height != height || block.hash.len() != 32
        || block.hash.iter().all(|b| *b == 0)
        || !tree.hash.eq_ignore_ascii_case(&display_hash(&block.hash))
    {
        return Err(Failure::unavailable("block_inconsistent", format!("{host} returned inconsistent Testnet block data.")));
    }
    let mut matching = block.transactions.iter().filter(|t| t.txid == txid);
    let compact = matching.next().ok_or_else(|| Failure::unavailable("missing_in_block", format!("{host} did not list the transaction in that block.")))?;
    if matching.next().is_some() {
        return Err(Failure::unavailable("duplicate_in_block", "Endpoint returned duplicate transaction entries."));
    }
    if compact.ironwood.iter().any(|a| a.commitment.len() != 32) {
        return Err(Failure::unavailable("compact_data_inconsistent", "Endpoint returned malformed Ironwood action data."));
    }
    Ok(Evidence {block_hash: block.hash, ironwood_actions: compact.ironwood.len()})
}
fn display_hash(b: &[u8]) -> String {
    hex::encode(b.iter().rev().copied().collect::<Vec<_>>())
}
// Only published, maintained cryptographic APIs are used. This is not full
// consensus validation: local proof checking and live block evidence are distinct.
fn verify_native(raw: Vec<u8>, expected_id: &str, expected_actions: usize) -> Result<usize, Failure> {
    if raw.is_empty() || raw.len() > MAX_TX_BYTES {
        return Err(Failure::invalid("invalid_size", "Invalid transaction size."));
    }
    let mut cursor = Cursor::new(&raw);
    let tx = Transaction::read(&mut cursor, BranchId::Nu8)
        .map_err(|_| Failure::invalid("decode_failed", "Could not decode this Zcash transaction with the pinned library."))?;
    if cursor.position() != raw.len() as u64 {
        return Err(Failure::invalid("trailing_bytes", "The decoded transaction did not consume the full payload."));
    }
    if !tx.txid().to_string().eq_ignore_ascii_case(expected_id) {
        return Err(Failure::invalid("txid_mismatch", "The library recomputed a different transaction ID."));
    }
    let data = tx.into_data();
    let bundle = data.ironwood_bundle().ok_or_else(|| Failure::invalid("not_ironwood", "No native Ironwood bundle was found."))?;
    if bundle.actions().len() != expected_actions || expected_actions == 0 {
        return Err(Failure::invalid("action_mismatch", "The raw bundle and compact block do not agree on Ironwood actions."));
    }
    let vk = IRONWOOD_KEY.get_or_init(|| VerifyingKey::build(OrchardCircuitVersion::PostNu6_3));
    bundle.verify_proof(vk)
        .map_err(|_| Failure::invalid("proof_failed", "The local native Ironwood proof did not verify."))?;
    Ok(raw.len())
}

async fn verify(State(app): State<App>, Json(input): Json<Claim>) -> Result<Json<Success>, Failure> {
    checked_height(input.expected_height)?;
    let id = claim_txid(&input.txid)?;
    let public_id = input.txid.to_ascii_lowercase();
    let slot = app.slots.try_acquire_owned().map_err(|_| Failure::unavailable("busy", "A verification is already running. Retry in a moment."))?;
    let (a,b) = tokio::join!(locate(NODE_HOSTS[0], id.clone()),locate(NODE_HOSTS[1],id.clone()));
    if matches!((&a,&b),(Err(e),Err(f)) if e.code()==tonic::Code::NotFound && f.code()==tonic::Code::NotFound) {
        return Err(Failure::invalid("tx_not_found", "Neither endpoint found this Testnet transaction."));
    }
    let a = a.map_err(|e| providers_err(NODE_HOSTS[0],e))?;
    let b = b.map_err(|e| providers_err(NODE_HOSTS[1],e))?;
    compare_heights(a.height,b.height,input.expected_height)?;
    if a.data != b.data {
        return Err(Failure::unavailable("transaction_disagreement", "The two endpoints returned different serialized transactions."));
    }
    let (left,right)=tokio::join!(inclusion(NODE_HOSTS[0],a.height,&id),inclusion(NODE_HOSTS[1],a.height,&id));
    let (left,right)=(left?,right?);
    if left.block_hash != right.block_hash || left.ironwood_actions != right.ironwood_actions {
        return Err(Failure::unavailable("block_disagreement", "The endpoints do not agree on block identity or Ironwood actions."));
    }
    let count=left.ironwood_actions;
    if count==0 {
        return Err(Failure::invalid("not_ironwood", "The matched public block entry contains no Ironwood actions."));
    }
    let name=public_id.clone();
    let n=tokio::task::spawn_blocking(move || {
        let _slot=slot;
        verify_native(a.data,&name,count)
    }).await.map_err(|_| Failure::unavailable("verifier_interrupted","The local verifier did not finish."))??;
    Ok(Json(Success {
        status:"verified",network:"Zcash Testnet",txid:public_id,height:input.expected_height,
        block_hash:display_hash(&left.block_hash),ironwood_actions:count,raw_transaction_bytes:n,nodes:NODE_HOSTS,
        proof:"Native Ironwood Halo2 proof verified locally",
        chain_evidence:"Two TLS endpoints agreed on transaction bytes, block hash, and inclusion",
    }))
}
async fn index() -> Html<&'static str> { Html(include_str!("../web/index.html")) }
async fn script() -> impl IntoResponse { ([(CONTENT_TYPE,"text/javascript; charset=utf-8")], include_str!("../web/app.js")) }
async fn sample() -> impl IntoResponse { ([(CONTENT_TYPE,"application/json")], include_str!("../fixtures/testnet.json")) }
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app=Router::new().route("/",get(index)).route("/app.js",get(script)).route("/api/demo",get(sample))
        .route("/api/verify",post(verify)).route("/health",get(|| async { "ok" }))
        .layer(DefaultBodyLimit::max(4096)).with_state(App {slots:Arc::new(Semaphore::new(1))});
    let address:SocketAddr="[::]:8080".parse()?;
    let listener=tokio::net::TcpListener::bind(address).await?;
    println!("Zcash Trust is listening on port 8080");
    axum::serve(listener,app).await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn code<T>(r:Result<T,Failure>)->Option<&'static str>{r.err().map(|e|e.code)}
    #[test] fn parses_display_id_in_protocol_order() {
        let s=format!("01{}ff","00".repeat(30));let tx=claim_txid(&s).unwrap();
        assert_eq!(tx[0],255);assert_eq!(tx[31],1);
        assert_eq!(display_hash(&tx),s);
    }
    #[test] fn rejects_bad_id() { assert_eq!(code(claim_txid(&"z".repeat(64))),Some("invalid_txid")); }
    #[test] fn rejects_height_before_activation() { assert_eq!(code(checked_height(MIN_IRONWOOD_TESTNET-1)),Some("invalid_height")); }
    #[test] fn wrong_height_and_missing_confirmation_fail() {
        assert!(compare_heights(4_761_526,4_761_526,4_761_526).is_ok());
        assert_eq!(code(compare_heights(4_761_526,4_761_526,4_761_527)),Some("height_mismatch"));
        assert_eq!(code(compare_heights(0,0,4_761_526)),Some("not_confirmed"));
        assert_eq!(code(compare_heights(4_761_526,4_761_527,4_761_526)),Some("height_disagreement"));
    }
}

