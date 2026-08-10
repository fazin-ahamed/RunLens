use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

const DAEMON_PORT_FILE: &str = ".runlens/daemon.port";
const DAEMON_PID_FILE: &str = ".runlens/daemon.pid";

pub fn port_file_path(base: &std::path::Path) -> PathBuf {
    base.join(DAEMON_PORT_FILE)
}

pub fn pid_file_path(base: &std::path::Path) -> PathBuf {
    base.join(DAEMON_PID_FILE)
}

pub async fn write_ports(base: &std::path::Path, tcp_port: u16, ws_port: u16) -> Result<PathBuf> {
    let path = port_file_path(base);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .context("creating .runlens/ for daemon port file")?;
    }
    let content = format!("{tcp_port}\n{ws_port}\n");
    atomic_write(&path, &content)
        .await
        .context("writing daemon port file")?;
    Ok(path)
}

pub async fn write_port(base: &std::path::Path, port: u16) -> Result<PathBuf> {
    write_ports(base, port, 0).await
}

pub async fn remove_port(base: &std::path::Path) {
    let path = port_file_path(base);
    let _ = tokio::fs::remove_file(&path).await;
}

pub async fn write_pid(base: &std::path::Path, pid: u32) -> Result<PathBuf> {
    let path = pid_file_path(base);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .context("creating .runlens/ for daemon pid file")?;
    }
    atomic_write(&path, &format!("{pid}\n"))
        .await
        .context("writing daemon pid file")?;
    Ok(path)
}

pub async fn remove_pid(base: &std::path::Path) {
    let path = pid_file_path(base);
    let _ = tokio::fs::remove_file(&path).await;
}

pub async fn remove_owned(base: &Path, pid: u32) {
    let path = pid_file_path(base);
    let owned = tokio::fs::read_to_string(&path)
        .await
        .ok()
        .and_then(|content| content.trim().parse::<u32>().ok())
        == Some(pid);
    if owned {
        remove_port(base).await;
        remove_pid(base).await;
    }
}

async fn atomic_write(path: &Path, content: &str) -> Result<()> {
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    let _ = tokio::fs::remove_file(&tmp).await;
    tokio::fs::write(&tmp, content).await?;
    #[cfg(windows)]
    {
        if path.exists() {
            replace_existing_windows(&tmp, path)?;
        } else {
            std::fs::rename(&tmp, path)?;
        }
    }
    #[cfg(not(windows))]
    tokio::fs::rename(&tmp, path).await?;
    Ok(())
}

#[cfg(windows)]
fn replace_existing_windows(temp: &Path, destination: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let mut replacement: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut replaced: Vec<u16> = destination.as_os_str().encode_wide().chain(Some(0)).collect();
    // Vectors stay alive and NUL-terminated; ReplaceFileW performs replacement atomically.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::ReplaceFileW(
            replaced.as_mut_ptr(),
            replacement.as_mut_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

pub async fn read_port(base: &std::path::Path) -> Result<u16> {
    let path = port_file_path(base);
    let content = tokio::fs::read_to_string(&path)
        .await
        .context("reading daemon port file")?;
    let port: u16 = content
        .lines()
        .next()
        .context("daemon port file is empty")?
        .parse()
        .context("parsing daemon port")?;
    Ok(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn read_port_uses_ipc_port_from_two_line_file() {
        let dir = tempfile::tempdir().unwrap();
        write_ports(dir.path(), 9877, 9876).await.unwrap();

        assert_eq!(read_port(dir.path()).await.unwrap(), 9877);
    }

    #[tokio::test]
    async fn pid_file_lifecycle_tracks_daemon_process() {
        let dir = tempfile::tempdir().unwrap();
        write_pid(dir.path(), 42).await.unwrap();
        assert_eq!(
            tokio::fs::read_to_string(pid_file_path(dir.path())).await.unwrap(),
            "42\n"
        );

        remove_pid(dir.path()).await;
        assert!(!pid_file_path(dir.path()).exists());
    }

    #[tokio::test]
    async fn owned_cleanup_does_not_remove_other_daemon_files() {
        let dir = tempfile::tempdir().unwrap();
        write_ports(dir.path(), 9877, 9876).await.unwrap();
        write_pid(dir.path(), 42).await.unwrap();

        remove_owned(dir.path(), 43).await;
        assert!(port_file_path(dir.path()).exists());
        assert!(pid_file_path(dir.path()).exists());

        remove_owned(dir.path(), 42).await;
        assert!(!port_file_path(dir.path()).exists());
        assert!(!pid_file_path(dir.path()).exists());
    }

    #[tokio::test]
    async fn discovery_files_replace_stale_contents() {
        let dir = tempfile::tempdir().unwrap();
        write_ports(dir.path(), 9877, 9876).await.unwrap();
        write_pid(dir.path(), 42).await.unwrap();
        write_ports(dir.path(), 9987, 9986).await.unwrap();
        write_pid(dir.path(), 43).await.unwrap();

        assert_eq!(read_port(dir.path()).await.unwrap(), 9987);
        assert_eq!(
            tokio::fs::read_to_string(pid_file_path(dir.path())).await.unwrap(),
            "43\n"
        );
    }
}
