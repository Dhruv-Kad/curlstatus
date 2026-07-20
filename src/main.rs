//! curlstatus — curl your server, get its health back.
//!
//! A dependency-free HTTP server (std only). It listens on a port and, for any
//! request, replies with a plain-text report: disk usage, CPU/GPU temperatures,
//! and Docker container status. Point `curl` at it and read.

use std::fmt::Write as _;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;

const DEFAULT_PORT: u16 = 9090;


// Helper commands 

/// Run a command returning trimmed stdout on success or None if it can't run
fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(cmd).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim_end().to_string())
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

/// Directory entry names sorted, for stable output. Empty on error.
fn read_dir_sorted(path: &str) -> Vec<String> {
    let mut names: Vec<String> = match fs::read_dir(path) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}
fn main() {
    let port = std::env::var("CURLSTATUS_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT);

    let listener = TcpListener::bind(("0.0.0.0", port)).unwrap_or_else(|e| {
        eprintln!("curlstatus: could not bind to port {port}: {e}");
        std::process::exit(1);
    });
    println!("curlstatus listening on http://0.0.0.0:{port}");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if let Err(e) = handle(stream) {
                    eprintln!("curlstatus: connection error: {e}");
                }
            }
            Err(e) => eprintln!("curlstatus: accept failed: {e}"),
        }
    }
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 1024];
    let _ = stream.read(&mut buf)?;

    let body = report();
    let response = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn report() -> String {
    let mut out = String::new();
    let host = read_trimmed("/proc/sys/kernel/hostname").unwrap_or_else(|| "server".into());

    let _ = writeln!(out, "curlstatus — {host}");
    let _ = writeln!(out, "{}", "=".repeat(40));

    section(&mut out, "DISK", disk());
    section(&mut out, "TEMPS", temps());
    section(&mut out, "DOCKER", docker());

    out
}

fn section(out: &mut String, title: &str, body: String) {
    let _ = writeln!(out, "\n[{title}]");
    if body.trim().is_empty() {
        let _ = writeln!(out, "  (nothing to report)");
    } else {
        for line in body.trim_end().lines() {
            let _ = writeln!(out, "  {line}");
        }
    }
}

fn disk() -> String {
    run("df", &["-h", "-x", "tmpfs", "-x", "devtmpfs"])
        .unwrap_or_else(|| "df unavailable".into())
}

/// CPU (and GPU) temperatures.
/// BE WARNED! GPU is some bulllshiiiittt
fn temps() -> String {
    let mut out = String::new();

    for zone in read_dir_sorted("/sys/class/thermal") {
        if !zone.starts_with("thermal_zone") {
            continue;
        }
        let base = format!("/sys/class/thermal/{zone}");
        let label = read_trimmed(&format!("{base}/type")).unwrap_or_else(|| zone.clone());
        if let Some(milli) = read_trimmed(&format!("{base}/temp")).and_then(|t| t.parse::<i64>().ok())
        {
            let _ = writeln!(out, "{label:<16} {:.1}°C", milli as f64 / 1000.0);
        }
    }

    if let Some(gpu) = run(
        "nvidia-smi",
        &["--query-gpu=temperature.gpu", "--format=csv,noheader"],
    ) {
        for (i, line) in gpu.lines().filter(|l| !l.trim().is_empty()).enumerate() {
            let _ = writeln!(out, "{:<16} {}°C", format!("GPU {i}"), line.trim());
        }
    }

    if out.is_empty() {
        out.push_str("no temperature sensors found");
    }
    out
}

/// Docker container status via `docker ps`
fn docker() -> String {
    match run(
        "docker",
        &["ps", "--all", "--format", "{{.Names}}\t{{.Status}}"],
    ) {
        Some(list) if !list.trim().is_empty() => list,
        Some(_) => "no containers".into(),
        None => "docker not available".into(),
    }
}

