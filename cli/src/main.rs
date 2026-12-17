// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! `ycash-pq-paperwallet`: make Ycash paper wallets offline, from the command line.

use std::io::{BufRead, IsTerminal, Write};
use std::process::exit;

use ycash_pq_paperlib::isolate::{self, Isolation};
use ycash_pq_paperlib::{
    from_phrase, generate, vanity, vanity_feasible, wallet_html, wallet_pdf, Entropy, Kind,
    Network, Request, Wallet, MAX_ADDRESSES,
};

const HELP: &str = "\
A paper wallet generator for Ycash post-quantum addresses. Runs offline.

USAGE:
    ycash-pq-paperwallet [FLAGS] [OPTIONS] [output]

FLAGS:
    -n, --nohd                 Give every address its own random secret. Normally one 24-word
                               recovery phrase derives every address on the sheet
        --testnet              Generate testnet addresses (same as --network test)
        --regtest              Generate regtest addresses (same as --network regtest)
        --require-isolation    Stop unless the operating system has cut this process off from
                               the network
        --no-isolation         Do not ask the operating system to cut the network off
    -h, --help                 Print this help
    -V, --version              Print the version

OPTIONS:
    -q, --falcon <N>           Number of FN-DSA-512 (Falcon) addresses, sqf... [default: 1 when no
                               other address is asked for]
    -s, --slh <N>              Number of SLH-DSA-SHA2-128s addresses, sqs... [default: 0]
    -z, --zaddrs <N>           Number of Sapling addresses, ys1... (not post-quantum) [default: 0]
    -t, --taddrs <N>           Number of transparent addresses, s1... (not post-quantum)
                               [default: 0]
    -e, --entropy <STRING>     Additional entropy, mixed with the operating system's. Any random
                               string. Asked for on the terminal when not given
    -f, --format <FORMAT>      Output format [default: json] [possible values: json, html, pdf]
        --network <NETWORK>    main, test or regtest [default: main]
        --vanity <PREFIX>      Search for one post-quantum address that continues with PREFIX
                               after its first three characters (no recovery phrase)
        --vanity-type <TYPE>   falcon or slh-dsa [default: falcon]
        --threads <N>          Threads for the vanity search [default: 1]
        --phrase-file <FILE>   Print the sheet of an existing recovery phrase (a file with the
                               12 to 24 words) instead of making a new one

ARGS:
    <output>    Name of the output file (required for html and pdf; json goes to the terminal
                without it). An existing file is never overwritten.

Post-quantum addresses are for PQREADY networks: ycashd 6.25 or later, once the upgrade is
active. No activation height is set on mainnet yet.";

struct Opts {
    request: Request,
    counts_given: bool,
    entropy: Option<String>,
    format: String,
    vanity: Option<String>,
    vanity_kind: Kind,
    threads: u32,
    phrase_file: Option<String>,
    require_isolation: bool,
    no_isolation: bool,
    output: Option<String>,
}

fn die(msg: impl std::fmt::Display) -> ! {
    eprintln!("error: {msg}");
    exit(2)
}

fn parse_opts() -> Opts {
    let mut o = Opts {
        request: Request::new(Network::Mainnet),
        counts_given: false,
        entropy: None,
        format: "json".into(),
        vanity: None,
        vanity_kind: Kind::Falcon,
        threads: 1,
        phrase_file: None,
        require_isolation: false,
        no_isolation: false,
        output: None,
    };
    o.request.falcon = 0;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        // `--name=value` and `--name value` both work.
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        let mut value = |what: &str| {
            inline
                .clone()
                .or_else(|| args.next())
                .unwrap_or_else(|| die(format!("{what} needs a value")))
        };
        let count = |what: &str, v: String| {
            v.parse::<u32>()
                .ok()
                .filter(|n| *n <= MAX_ADDRESSES)
                .unwrap_or_else(|| {
                    die(format!(
                        "{what}: '{v}' is not a number of addresses (0 to {MAX_ADDRESSES})"
                    ))
                })
        };
        match name.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                exit(0)
            }
            "-V" | "--version" => {
                println!("{}", ycash_pq_paperlib::generator());
                exit(0)
            }
            "-n" | "--nohd" => o.request.hd = false,
            "--testnet" => o.request.network = Network::Testnet,
            "--regtest" => o.request.network = Network::Regtest,
            "--require-isolation" => o.require_isolation = true,
            "--no-isolation" => o.no_isolation = true,
            "--network" => {
                let v = value("--network");
                o.request.network = Network::from_name(&v)
                    .unwrap_or_else(|| die(format!("unknown network '{v}' (main, test, regtest)")));
            }
            "-q" | "--falcon" | "-s" | "--slh" | "-z" | "--zaddrs" | "-t" | "--taddrs" => {
                let n = count(&name, value(&name));
                o.counts_given = true;
                match name.as_str() {
                    "-q" | "--falcon" => o.request.falcon = n,
                    "-s" | "--slh" => o.request.slh = n,
                    "-z" | "--zaddrs" => o.request.sapling = n,
                    _ => o.request.transparent = n,
                }
            }
            "-e" | "--entropy" => o.entropy = Some(value("--entropy")),
            "-f" | "--format" => {
                o.format = value("--format");
                if !["json", "html", "pdf"].contains(&o.format.as_str()) {
                    die(format!("unknown format '{}' (json, html, pdf)", o.format));
                }
            }
            "--vanity" => o.vanity = Some(value("--vanity")),
            "--vanity-type" => {
                o.vanity_kind = match value("--vanity-type").as_str() {
                    "falcon" => Kind::Falcon,
                    "slh-dsa" | "slh" => Kind::SlhDsa,
                    v => die(format!("unknown vanity type '{v}' (falcon, slh-dsa)")),
                }
            }
            "--threads" => {
                let v = value("--threads");
                o.threads = v
                    .parse()
                    .ok()
                    .filter(|n| (1..=256).contains(n))
                    .unwrap_or_else(|| die(format!("--threads: '{v}' is not 1 to 256")));
            }
            "--phrase-file" => o.phrase_file = Some(value("--phrase-file")),
            s if s.starts_with('-') && s.len() > 1 => {
                die(format!("unknown option '{s}' (see --help)"))
            }
            _ if o.output.is_none() => o.output = Some(arg),
            _ => die("more than one output file named"),
        }
    }
    if !o.counts_given {
        o.request.falcon = 1;
    }
    if o.format != "json" && o.output.is_none() {
        die(format!("an output file name is needed for {}", o.format));
    }
    if o.vanity.is_some() && (o.counts_given || o.phrase_file.is_some()) {
        die("--vanity makes one post-quantum address: no counts and no --phrase-file with it");
    }
    if o.no_isolation && o.require_isolation {
        die("--no-isolation and --require-isolation contradict each other");
    }
    o
}

/// The user's extra entropy: the option, or a line typed at the terminal. Nothing is asked when
/// there is no terminal (a script) or no key is drawn (`--phrase-file`).
fn user_entropy(o: &Opts) -> String {
    if let Some(e) = &o.entropy {
        return e.clone();
    }
    if o.phrase_file.is_some() || !std::io::stdin().is_terminal() {
        return String::new();
    }
    eprintln!(
        "Provide additional entropy for generating random numbers. Type in a string of random \
         characters, press [ENTER] when done"
    );
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    line
}

fn write_new(path: &str, bytes: &[u8]) -> std::io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut f = opts.open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

fn make(o: &Opts) -> Result<Wallet, String> {
    if let Some(path) = &o.phrase_file {
        let phrase =
            std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        return from_phrase(&o.request, &phrase).map_err(|e| e.to_string());
    }
    if let Some(prefix) = &o.vanity {
        // Refuse an impossible prefix before asking for entropy.
        let target =
            vanity_feasible(o.request.network, o.vanity_kind, prefix).map_err(|e| e.to_string())?;
        let mut entropy = Entropy::from_os(user_entropy(o).as_bytes())?;
        eprintln!(
            "Searching for an address starting with \"{target}\" on {} thread(s)...",
            o.threads
        );
        let progress = |n: u64| eprint!("\r{n} keys tried");
        let w = vanity(
            o.request.network,
            o.vanity_kind,
            prefix,
            o.threads,
            &mut entropy,
            &progress,
        )
        .map_err(|e| e.to_string());
        eprintln!();
        return w;
    }
    let mut entropy = Entropy::from_os(user_entropy(o).as_bytes())?;
    let r = &o.request;
    eprint!(
        "Generating {} FN-DSA-512, {} SLH-DSA, {} Sapling and {} transparent address(es)...",
        r.falcon, r.slh, r.sapling, r.transparent
    );
    let w = generate(r, &mut entropy).map_err(|e| e.to_string());
    eprintln!("{}", if w.is_ok() { "[OK]" } else { "[ERROR]" });
    w
}

fn main() {
    let o = parse_opts();
    // Before any key exists, and before any thread starts.
    if !o.no_isolation {
        match isolate::enter() {
            Isolation::Isolated(how) => {
                eprintln!("network: cut off by the operating system ({how})")
            }
            Isolation::NotIsolated(why) if o.require_isolation => {
                die(format!("--require-isolation: {why}"))
            }
            Isolation::NotIsolated(why) => eprintln!(
                "network: NOT cut off by the operating system ({why}). This program has no \
                 network code, but for real funds use a computer that is offline."
            ),
        }
    }
    if let Some(path) = &o.output {
        if std::path::Path::new(path).exists() {
            die(format!(
                "{path} exists; an output file is never overwritten"
            ));
        }
    }
    let wallet = make(&o).unwrap_or_else(|e| die(e));
    let bytes = match o.format.as_str() {
        "html" => wallet_html(&wallet).into_bytes(),
        "pdf" => wallet_pdf(&wallet),
        _ => wallet.to_json_string().into_bytes(),
    };
    match &o.output {
        None => {
            let _ = std::io::stdout().write_all(&bytes);
        }
        Some(path) => {
            write_new(path, &bytes).unwrap_or_else(|e| die(format!("cannot write {path}: {e}")));
            eprintln!(
                "Wrote {path} ({}). It holds private keys: print it, then delete it safely.",
                o.format
            );
        }
    }
}
