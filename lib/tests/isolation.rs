// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! `isolate::enter` against a real socket: once it reports the process isolated, a TCP
//! connection to a listener on this machine must fail. The parent listens and starts this same
//! binary as a child; the child isolates itself and tries to connect.

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use ycash_pq_paperlib::isolate;

const CHILD: &str = "YPW_ISOLATION_CHILD";

fn child(addr: &str) {
    let addr: SocketAddr = addr.parse().expect("the parent passes a socket address");
    let before = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).is_ok();
    let state = isolate::enter();
    let after = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).is_ok();
    println!(
        "before={before} isolated={} after={after} ({state:?})",
        state.is_isolated()
    );
}

fn main() {
    if let Ok(addr) = std::env::var(CHILD) {
        return child(&addr);
    }
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let addr = listener.local_addr().unwrap().to_string();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env(CHILD, &addr)
        .output()
        .expect("the child runs");
    let report = String::from_utf8_lossy(&out.stdout).to_string();
    println!("isolation: {}", report.trim());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        report.contains("before=true"),
        "the listener was reachable first"
    );
    if report.contains("isolated=true") {
        assert!(report.contains("after=false"), "isolated, yet it connected");
    } else {
        // The OS refused the isolation (a CI container, a hardened kernel): reported, not hidden.
        assert!(report.contains("isolated=false"));
        if std::env::var("YPW_REQUIRE_ISOLATION").is_ok() {
            panic!("isolation was required and is not available: {report}");
        }
    }
    println!("isolation: ok");
}
