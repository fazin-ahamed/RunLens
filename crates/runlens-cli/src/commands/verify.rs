pub fn run(workspace: &crate::paths::WorkspacePaths, session_id: &str, json: bool) -> anyhow::Result<()> {
    let repo = runlens_storage::Repository::open(&workspace.db_path)?;
    let report = match repo.get_session(session_id) {
        Err(e) => serde_json::json!({
            "session_id": session_id,
            "status": "fail",
            "errors": e.to_string(),
        }),
        Ok(_) => {
            let events = repo.list_events(session_id)?;
            if events.is_empty() {
                serde_json::json!({
                    "session_id": session_id,
                    "status": "fail",
                    "events": 0,
                    "errors": "session contains no events",
                })
            } else {
                match runlens_core::chain::verify_chain(&events) {
                    Ok(()) => serde_json::json!({
                        "session_id": session_id,
                        "status": "ok",
                        "events": events.len(),
                    }),
                    Err(e) => serde_json::json!({
                        "session_id": session_id,
                        "status": "fail",
                        "events": events.len(),
                        "errors": format!("{e:?}"),
                    }),
                }
            }
        },
    };
    let failed = report.get("status").and_then(|v| v.as_str()) == Some("fail");
    if json {
        crate::output::render_json(&report)?;
    } else {
        let s = report.get("status").and_then(|v| v.as_str()).unwrap_or("");
        let n = report.get("events").and_then(|v| v.as_u64()).unwrap_or(0);
        println!("verify {session_id}\n  status: {s}\n  events: {n}");
        if failed {
            if let Some(errs) = report.get("errors") {
                eprintln!("  failure: {errs}");
            }
        }
    }
    if failed {
        anyhow::bail!("session verification failed: {session_id}");
    }
    Ok(())
}
