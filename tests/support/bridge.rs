// SPDX-License-Identifier: MIT
// Reconstruct the upstream test witness from its MIT-licensed fixture.
// Optional local-chain substitutions preserve field lengths. We recompute
// the receipt leaf, header and every sparse Merkle commitment.
use sha3::{Digest, Keccak256};
use sparse_merkle_tree::{H256, SparseMerkleTree, blake2b::Blake2bHasher, default_store::DefaultStore};

pub const REPLAY: &str = "ce2af4461cc6062998febffea311866388e8c869af0cf89ce832dadcd3521f2700000000";
pub const CONTRACT: &str = "cd62e77cfe0386343c15c13528675aae9925d7ae";
pub const EXTRA: &[u8] = b"sudt_extra_data";

pub fn args(light_script_hash: &[u8]) -> Vec<u8> {
    [hex::decode(CONTRACT).unwrap().as_slice(), &[0; 20], light_script_hash].concat()
}
fn vector(bytes: &[u8]) -> Vec<u8> {
    [(bytes.len() as u32).to_le_bytes().as_slice(), bytes].concat()
}
fn table(items: &[&[u8]]) -> Vec<u8> {
    let mut offsets = vec![0; items.len() + 1];
    let mut end = 4 * offsets.len();
    for (offset, item) in offsets[1..].iter_mut().zip(items) {
        *offset = end as u32;
        end += item.len();
    }
    offsets[0] = end as u32;
    let mut result: Vec<_> = offsets.into_iter().flat_map(u32::to_le_bytes).collect();
    for item in items {
        result.extend(*item);
    }
    result
}

pub fn lock_payload(mode: u8, proof: &[u8], indices: &[u8], smt: &[u8]) -> Vec<u8> {
    table(&[&[mode], &vector(proof), &vector(indices), &vector(smt)])
}

pub fn type_data(owner: &[u8], fee: u128) -> Vec<u8> {
    table(&[&vector(owner), &fee.to_le_bytes()])
}

pub fn burn_data(lock_code: &[u8], lock_args: &[u8], amount: u128, fee: u128) -> Vec<u8> {
    assert_eq!(lock_code.len(), 32);
    assert_eq!(lock_args.len(), 72);
    [
        &[0x77; 20][..],
        &lock_args[20..40],
        &lock_args[..20],
        &lock_args[40..],
        lock_code,
        &amount.to_le_bytes(),
        &fee.to_le_bytes(),
    ]
    .concat()
}

pub struct Proof {
    pub data: Vec<u8>,
    pub recipient: Vec<u8>,
    pub spv: Vec<u8>,
    pub smt: Vec<u8>,
}

pub fn proof(local: Option<(&[u8], &[u8])>) -> Proof {
    let upstream = include_str!("../../.deps/upstream/ckb-contracts/tests/src/bridge.rs");
    let hex = upstream.split_once("spv_proof: \"").unwrap().1.split_once('"').unwrap().0;
    let mut bytes = hex::decode(hex).unwrap();
    assert_eq!(bytes.len(), 2295);
    let mut receipt = bytes[44..889].to_vec();
    let mut header = bytes[893..1429].to_vec();
    let mut leaf = bytes[1441..].to_vec();
    assert_eq!(&leaf[9..], receipt);
    assert_eq!(&receipt[717..753], hex::decode(REPLAY).unwrap());
    let old = Keccak256::digest(&leaf);
    let offset = header.windows(32).position(|v| v == &old[..]).unwrap();
    if let Some((recipient, replay)) = local {
        receipt[589..662].copy_from_slice(recipient);
        receipt[717..753].copy_from_slice(replay);
        leaf[9..].copy_from_slice(&receipt);
        header[offset..offset + 32].copy_from_slice(&Keccak256::digest(&leaf));
        bytes[44..889].copy_from_slice(&receipt);
        bytes[893..1429].copy_from_slice(&header);
        bytes[1441..].copy_from_slice(&leaf);
    }
    let hash: [u8; 32] = Keccak256::digest(&header).into();
    let mut tree = SparseMerkleTree::<Blake2bHasher, H256, DefaultStore<H256>>::default();
    for i in 0u8..100 {
        let mut key = [0; 32];
        key[0] = i;
        let value = if i == 45 { hash } else { [i; 32] };
        tree.update(key.into(), value.into()).unwrap();
    }
    let mut key = [0; 32];
    key[0] = 45;
    let smt = tree.merkle_proof(vec![key.into()]).unwrap().compile(vec![(key.into(), hash.into())]).unwrap();
    let root = tree.root().as_slice();
    if local.is_none() {
        assert_eq!(hex::encode(hash), "9485ad52a452389c67ea2364ae42c7a8772c54da7fa2929a6b2bf5261874298e");
        assert_eq!(
            root,
            &[
                175, 67, 243, 141, 58, 48, 69, 47, 119, 171, 231, 65, 46, 177, 226, 106, 51, 80, 177, 154, 197, 96, 93, 198,
                1, 140, 58, 88, 207, 8, 99, 82
            ]
        );
    }
    let data = [root, &0u64.to_le_bytes(), &100u64.to_le_bytes()].concat();
    Proof { data, recipient: receipt[589..662].to_vec(), smt: smt.0, spv: bytes }
}
