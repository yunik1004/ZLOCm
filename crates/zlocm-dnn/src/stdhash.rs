//! The iteration order of libstdc++'s `std::unordered_map` with unique keys, which MIOpen's serialized forms follow:
//! a problem's tensors (`std::unordered_map<miopenTensorArgumentId_t, TensorDescriptor>`, written by nlohmann::json
//! as an array of pairs in that order) and a database record's entries (`std::unordered_map<std::string,
//! std::string>`, `db_record.hpp`). libstdc++ (`hashtable.h`, `hashtable_c++0x.cc`) keeps one singly-linked list in
//! which each bucket's nodes are adjacent: a key whose bucket has nodes goes first among them, any other first in the
//! list; a rehash reinserts the nodes in list order the same way. Buckets follow `_Prime_rehash_policy` (load factor
//! 1): 1 until the first insertion, then 13, then the first listed prime not below twice the count.

/// `__prime_list` of `hashtable-aux.cc` (64-bit), as far as MIOpen's maps grow; past it the next prime is taken.
const PRIMES: [u64; 64] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 103, 109, 113, 127,
    137, 139, 149, 157, 167, 179, 193, 199, 211, 227, 241, 257, 277, 293, 313, 337, 359, 383, 409, 439, 467, 503, 541,
    577, 619, 661, 709, 761, 823, 887, 953, 1031, 1109, 1193, 1289,
];

/// `__fast_bkt` of `_M_next_bkt`.
const FAST_BKT: [u64; 14] = [2, 2, 2, 3, 5, 5, 7, 7, 11, 11, 11, 11, 13, 13];

/// The keys of an `std::unordered_map` in its iteration order, with the bucket state that decides it.
#[derive(Clone, Debug)]
pub struct Order<K> {
    /// The nodes in list order, each with its hash code.
    nodes: Vec<(K, u64)>,
    buckets: u64,
    next_resize: u64,
}

impl<K> Default for Order<K> {
    fn default() -> Self {
        Self { nodes: Vec::new(), buckets: 1, next_resize: 0 }
    }
}

/// `_M_next_bkt(n)`: the bucket count for at least `n` and the element count that triggers the next growth.
fn next_bkt(n: u64) -> (u64, u64) {
    if n < FAST_BKT.len() as u64 {
        if n == 0 {
            return (1, 0);
        }
        let b = FAST_BKT[n as usize];
        return (b, b);
    }
    let b = PRIMES[6..].iter().copied().find(|&p| p >= n).unwrap_or_else(|| {
        let prime = |v: u64| v > 1 && (2..).take_while(|d| d * d <= v).all(|d| !v.is_multiple_of(d));
        (n..).find(|&v| prime(v)).unwrap_or(n)
    });
    (b, b)
}

impl<K: PartialEq> Order<K> {
    /// The keys in iteration order.
    pub fn iter(&self) -> impl Iterator<Item = &K> {
        self.nodes.iter().map(|(k, _)| k)
    }

    pub fn contains(&self, k: &K) -> bool {
        self.nodes.iter().any(|(x, _)| x == k)
    }

    /// Links a node as `_M_insert_bucket_begin` does, for `buckets` buckets.
    fn link(nodes: &mut Vec<(K, u64)>, buckets: u64, k: K, hash: u64) {
        let b = hash % buckets;
        match nodes.iter().position(|(_, h)| h % buckets == b) {
            Some(i) => nodes.insert(i, (k, hash)),
            None => nodes.insert(0, (k, hash)),
        }
    }

    /// Inserts `k` with hash code `hash` unless present (`try_emplace`, `emplace`, `operator[]`); whether it was new.
    pub fn insert(&mut self, k: K, hash: u64) -> bool {
        if self.contains(&k) {
            return false;
        }
        let n = self.nodes.len() as u64;
        // `_M_need_rehash(buckets, n, 1)`.
        if n + 1 > self.next_resize {
            let min = (n + 1).max(if self.next_resize == 0 { 11 } else { 0 });
            if min >= self.buckets {
                let (b, next) = next_bkt((min + 1).max(self.buckets * 2));
                self.next_resize = next;
                let old = std::mem::take(&mut self.nodes);
                for (k, h) in old {
                    Self::link(&mut self.nodes, b, k, h);
                }
                self.buckets = b;
            } else {
                self.next_resize = self.buckets;
            }
        }
        Self::link(&mut self.nodes, self.buckets, k, hash);
        true
    }

    /// Unlinks `k` (`erase`); the buckets stay.
    pub fn remove(&mut self, k: &K) -> bool {
        let before = self.nodes.len();
        self.nodes.retain(|(x, _)| x != k);
        self.nodes.len() != before
    }
}

/// `std::_Hash_bytes` (64-bit), libstdc++'s MurmurHash2 variant.
pub fn hash_bytes(b: &[u8], seed: u64) -> u64 {
    const MUL: u64 = (0xc6a4_a793 << 32) + 0x5bd1_e995;
    let shift_mix = |v: u64| v ^ (v >> 47);
    let mut hash = seed ^ (b.len() as u64).wrapping_mul(MUL);
    let (chunks, rest) = b.as_chunks::<8>();
    for &c in chunks {
        let data = shift_mix(u64::from_le_bytes(c).wrapping_mul(MUL)).wrapping_mul(MUL);
        hash ^= data;
        hash = hash.wrapping_mul(MUL);
    }
    if !rest.is_empty() {
        let data = rest.iter().rev().fold(0u64, |acc, &x| (acc << 8) + u64::from(x));
        hash ^= data;
        hash = hash.wrapping_mul(MUL);
    }
    hash = shift_mix(hash).wrapping_mul(MUL);
    shift_mix(hash)
}

/// `std::hash<std::string>`.
pub fn hash_str(s: &str) -> u64 {
    hash_bytes(s.as_bytes(), 0xc70f_6907)
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-dnn/stdhash.rs"]
mod tests;
