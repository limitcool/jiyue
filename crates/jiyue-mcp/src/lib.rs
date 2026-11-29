//! jiyue-mcp: a local MCP (Model Context Protocol) server over stdio. It lets AI agents read
//! and, unless started with `--read-only`, edit the notes of one Jiyue vault.
//!
//! Modules: `protocol` (JSON-RPC framing), `server` (method dispatch and the serve loop),
//! `tools` (tool schemas and handlers), `resources` (`jiyue://note/...`), `catalog` (in-memory
//! search index and link graph), `vault` (the path boundary), `analysis` (per-note facts),
//! `config` (command line), `app` (the state shared by all handlers).
//!
//! Stdout carries protocol messages only. Logs go to stderr.

pub mod analysis;
pub mod app;
pub mod catalog;
pub mod config;
pub mod protocol;
pub mod resources;
pub mod server;
pub mod tools;
pub mod vault;

#[cfg(test)]
mod testutil;

use std::io::{self, BufRead, BufReader, Write};

/// Runs the MCP stdio server for `jiyue mcp <args>` using process stdin/stdout.
pub fn run_stdio_cli<I, S>(args: I) -> i32
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    run_stdio_with_io(args, BufReader::new(stdin.lock()), &mut stdout)
}

/// Runs the MCP stdio CLI against caller-supplied `reader` and `writer` (used by tests).
pub fn run_stdio_with_io<I, S, R, W>(args: I, reader: R, writer: &mut W) -> i32
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    R: BufRead,
    W: Write,
{
    let cli = match config::parse_args(args) {
        Ok(cli) => cli,
        Err(message) => {
            eprintln!("jiyue mcp: {message}\n{}", config::USAGE);
            return 2;
        }
    };
    let cfg = match cli {
        config::Cli::Help => {
            eprintln!("{}", config::USAGE);
            return 0;
        }
        config::Cli::Run(cfg) => cfg,
    };

    let mode = match (cfg.read_only, cfg.allow_delete) {
        (true, _) => "read-only",
        (false, true) => "read-write, delete enabled",
        (false, false) => "read-write",
    };
    let application = match app::App::open(cfg) {
        Ok(app) => app,
        Err(message) => {
            eprintln!("jiyue mcp: {message}");
            return 1;
        }
    };
    let shown = application.root.path().display().to_string();
    let shown = shown.strip_prefix(r"\\?\").unwrap_or(&shown);
    eprintln!(
        "jiyue mcp: vault {shown} ({} notes, {mode})",
        application.catalog.len()
    );

    let mut srv = server::Server::new(application);
    match server::serve(&mut srv, reader, writer) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("jiyue mcp: stdio error: {err}");
            1
        }
    }
}
