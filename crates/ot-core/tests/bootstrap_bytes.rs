//! The receiver's upload for Ferret's first-round bootstrap (74,164 COTs at the
//! smallest regular-LPN parameters): SoftSpoken sends 128/k bits per COT where
//! KOS sends 128.
use itybity::ToBits;
use mpz_core::Block;
use mpz_ot_core::{
    kos,
    rcot::{RCOTReceiver, RCOTSender},
    softspoken,
};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha12Rng;

const COUNT: usize = 74_164;

fn seeds() -> (Block, [Block; 128], [[Block; 2]; 128]) {
    let mut rng = ChaCha12Rng::seed_from_u64(3);
    let delta: Block = rng.random::<[u8; 16]>().into();
    let r: [[Block; 2]; 128] = std::array::from_fn(|_| [rng.random(), rng.random()]);
    let s: Vec<Block> = delta
        .iter_lsb0()
        .zip(r)
        .map(|(b, x)| if b { x[1] } else { x[0] })
        .collect();
    (delta, s.try_into().unwrap(), r)
}

fn size<T: serde::Serialize>(m: &T) -> usize {
    bincode::serialized_size(m).unwrap() as usize
}

fn kos_upload() -> usize {
    let (delta, ss, rs) = seeds();
    let mut s = kos::Sender::new(kos::SenderConfig::default(), delta).setup(ss);
    let mut r = kos::Receiver::new(kos::ReceiverConfig::default()).setup(rs);
    s.alloc(COUNT).unwrap();
    r.alloc(COUNT).unwrap();
    let mut up = 0;
    while r.wants_extend() {
        let m = r.extend().unwrap();
        up += size(&m);
        s.extend(m).unwrap();
    }
    let c = r.check(s.check_start()).unwrap();
    up += size(&c);
    s.check(c).unwrap();
    up
}

fn softspoken_upload(k: usize) -> usize {
    let (delta, ss, rs) = seeds();
    let sc = softspoken::SenderConfig::builder().k(k).build().unwrap();
    let rc = softspoken::ReceiverConfig::builder().k(k).build().unwrap();
    let (mut r, corrections) = softspoken::Receiver::new(rc).setup(rs).corrections();
    let mut up = size(&corrections);
    let mut s = softspoken::Sender::new(sc, delta)
        .setup(ss)
        .corrections(corrections);
    s.alloc(COUNT).unwrap();
    r.alloc(COUNT).unwrap();
    while r.wants_extend() {
        let m = r.extend().unwrap();
        up += size(&m);
        s.extend(m).unwrap();
    }
    let c = r.check(s.check_start()).unwrap();
    up += size(&c);
    s.check(c).unwrap();
    up
}

#[test]
fn softspoken_shrinks_the_ferret_bootstrap_upload() {
    let kos = kos_upload();
    // Measured: KOS 1,192,264 B; SoftSpoken 601,152 (k=2), 303,680 (k=4),
    // 154,944 (k=8).
    assert!((1_150_000..1_250_000).contains(&kos), "kos {kos}");
    for (k, at_most) in [
        (2, kos / 2 + 20_000),
        (4, kos / 4 + 10_000),
        (8, kos / 8 + 10_000),
    ] {
        let up = softspoken_upload(k);
        assert!(up <= at_most, "k={k}: {up} B, expected at most {at_most}");
    }
}
