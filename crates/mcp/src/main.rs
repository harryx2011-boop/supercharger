//! supercharge-mcp: Supercharger's tools for coding agents (Claude Code, Codex, Gemini) as a stdio
//! MCP server, in place of ResourceManager (plan 2026-11-09-v0.3, goal 10). Runs as Harry at
//! Medium integrity and reaches the service only through its pipe verbs (threat model R18).

mod gate;
mod server;

fn main() {
    server::serve(std::io::stdin().lock(), std::io::stdout(), &gate::Live);
}

#[cfg(test)]
mod tests;
