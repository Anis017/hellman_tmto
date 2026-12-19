use clap::Parser;
use sha2::{Digest, Sha256};
use std::collections::hash_map::RandomState;
use std::env;
use std::fs::{self, File};
use std::hash::{BuildHasher, Hasher};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;

const MAX_DOMAIN: u64 = 274877906943; // 2**38 - 1
const BITS: u32 = 38;

/// Basic Hellman TMTO Table construction aimed to cover a 38-bits unsigned integer probability
/// space against a SHA256 hashing function.
/// Reduction functions are supposed to be a right rotation of N bits such that there are at most
/// 255 admissible reduction functions.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Number of tables to generate, limited to 255 tables.
    #[arg(short, long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=255))]
    ntables: u8,
    /// Number of chains.
    nchains: u64,
    /// Number of columns excluding the endpoints.
    ncolumns: u64,
    /// Path to directory storing table(s)
    #[arg(default_value=default_table_path().into_os_string())]
    path: PathBuf,
}

fn default_table_path() -> PathBuf {
    let mut path = env::current_dir().expect("Could not access current directory. Are rights correctly set?");
    path.push("tables");
    path
}

/// Random u64 from std only (RandomState is seeded randomly by the OS).
fn rand_u64() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// One-way function f: SHA-256 of the value encoded as 8 little-endian bytes.
#[inline]
fn f(x: u64) -> [u8; 32] {
    Sha256::digest(x.to_le_bytes()).into()
}

/// Reduction R_n: read the digest as a little-endian 256-bit integer, rotate right by `n`
/// bits (1..=255), keep the 38 most significant bits. Only the top 64-bit limb is needed.
#[inline]
fn reduce(d: &[u8; 32], n: u32) -> u64 {
    let limb = |i: u32| u64::from_le_bytes(d[8 * i as usize..8 * i as usize + 8].try_into().unwrap());
    let (q, r) = (n / 64, n % 64);
    let a = limb((3 + q) % 4);
    let top = if r == 0 { a } else { (a >> r) | (limb((4 + q) % 4) << (64 - r)) };
    top >> (64 - BITS)
}

fn chain_end(start: u64, ncolumns: u64, n: u32) -> u64 {
    let mut x = start;
    for _ in 0..ncolumns {
        x = reduce(&f(x), n);
    }
    x
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let (ntables, nchains, ncolumns) = (args.ntables as usize, args.nchains as usize, args.ncolumns);

    // Distinct reduction parameters N in 1..=255 (Fisher-Yates shuffle, keep the first ntables).
    let mut ns: Vec<u32> = (1..=255).collect();
    for i in (1..ns.len()).rev() {
        ns.swap(i, (rand_u64() % (i as u64 + 1)) as usize);
    }
    ns.truncate(ntables);
    // Random 38-bit base for each table's starting points (incremented per chain).
    let bases: Vec<u64> = (0..ntables).map(|_| rand_u64() & MAX_DOMAIN).collect();

    // Jobs = (table, chain); workers send endpoints back by message passing.
    let total = ntables * nchains;
    let next = AtomicUsize::new(0);
    let mut ends = vec![vec![0u64; nchains]; ntables];
    let nthreads = thread::available_parallelism().map_or(1, |p| p.get());
    let (tx, rx) = mpsc::channel::<(usize, usize, u64)>();

    thread::scope(|s| {
        let (ns, bases, next) = (&ns, &bases, &next);
        for _ in 0..nthreads {
            let tx = tx.clone();
            s.spawn(move || {
                loop {
                    let job = next.fetch_add(1, Ordering::Relaxed);
                    if job >= total {
                        break;
                    }
                    let (t, c) = (job / nchains, job % nchains);
                    let start = bases[t].wrapping_add(c as u64) & MAX_DOMAIN;
                    tx.send((t, c, chain_end(start, ncolumns, ns[t]))).unwrap();
                }
            });
        }
        drop(tx);
        for (t, c, e) in rx {
            ends[t][c] = e;
        }
    });

    // One file per table, named after N, inside the target directory.
    fs::create_dir_all(&args.path)?;
    for (t, &n) in ns.iter().enumerate() {
        let mut w = BufWriter::new(File::create(args.path.join(n.to_string()))?);
        writeln!(w, "nchains :{} , ncolumn :{} , redu :{}", nchains, ncolumns, n)?;
        for (c, e) in ends[t].iter().enumerate() {
            writeln!(w, "{} , {}", bases[t].wrapping_add(c as u64) & MAX_DOMAIN, e)?;
        }
    }
    Ok(())
}
