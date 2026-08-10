pub async fn run(workspace: &crate::paths::WorkspacePaths, http_port: Option<u16>) -> anyhow::Result<()> {
    if !workspace.db_path.exists() {
        anyhow::bail!(
            "no runlens store at {}. run `runlens init` first",
            workspace.db_path.display()
        );
    }
    let repo = runlens_storage::Repository::open(&workspace.db_path)?;
    match http_port {
        Some(port) => runlens_mcp::http(repo, port).await,
        None => runlens_mcp::stdio(repo).await,
    }
}
