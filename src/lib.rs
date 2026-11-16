mod error;
mod types;

pub use error::{MumuError, Result};
pub use types::{
    ControlAction, GpuMode, Idx, NetBridgeIpMode, PerformanceMode, PlayerInfo, RendererMode,
    RendererStrategy, ResolutionMode, Setting, SimuKey, Slot, SlotIndex, VmIndex,
};

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::process::Command;

#[derive(Clone)]
pub struct MumuCli {
    exe: PathBuf,
}

impl MumuCli {
    pub fn new(exe: impl Into<PathBuf>) -> Self {
        Self { exe: exe.into() }
    }

    pub fn from_path() -> Self {
        Self::new("mumu")
    }

    async fn run(&self, args: &[&str]) -> Result<Vec<u8>> {
        let out = Command::new(&self.exe).args(args).output().await?;
        if !out.status.success() {
            return Err(MumuError::NonZeroExit {
                code: out.status.code(),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        Ok(out.stdout)
    }

    async fn run_text(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8(self.run(args).await?)?)
    }

    pub async fn version(&self) -> Result<String> {
        Ok(self.run_text(&["version"]).await?.trim().to_string())
    }

    pub async fn info(
        &self,
        vmindex: impl Into<VmIndex>,
    ) -> Result<BTreeMap<SlotIndex, PlayerInfo>> {
        let idx = vmindex.into().to_arg();
        let raw = self.run_text(&["info", "--vmindex", &idx]).await?;
        parse_info_output(&raw)
    }

    pub async fn info_all(&self) -> Result<BTreeMap<SlotIndex, PlayerInfo>> {
        self.info(VmIndex::All).await
    }

    pub async fn info_raw(&self, index: SlotIndex) -> Result<String> {
        let i = index.to_string();
        self.run_text(&["info", "--vmindex", &i]).await
    }

    pub async fn info_one(&self, index: SlotIndex) -> Result<PlayerInfo> {
        self.info(VmIndex::One(index))
            .await?
            .remove(&index)
            .ok_or_else(|| MumuError::NonZeroExit {
                code: None,
                stderr: format!("no info returned for slot {index}"),
            })
    }

    pub async fn control(&self, vmindex: impl Into<VmIndex>, action: ControlAction) -> Result<()> {
        let idx = vmindex.into().to_arg();
        self.run(&["control", "--vmindex", &idx, action.as_str()])
            .await?;
        Ok(())
    }

    pub async fn launch(&self, index: SlotIndex) -> Result<()> {
        self.control(index, ControlAction::Launch).await
    }

    pub async fn shutdown(&self, index: SlotIndex) -> Result<()> {
        self.control(index, ControlAction::Shutdown).await
    }

    pub async fn restart(&self, index: SlotIndex) -> Result<()> {
        self.control(index, ControlAction::Restart).await
    }

    pub async fn show_window(&self, index: SlotIndex) -> Result<()> {
        self.control(index, ControlAction::ShowWindow).await
    }

    pub async fn hide_window(&self, index: SlotIndex) -> Result<()> {
        self.control(index, ControlAction::HideWindow).await
    }

    pub async fn create(&self, number: u32, mini: bool) -> Result<()> {
        let n = number.to_string();
        let mut args = vec!["create", "--number", &n];
        if mini {
            args.push("--mini");
        }
        self.run(&args).await?;
        Ok(())
    }

    pub async fn clone_player(&self, vmindex: impl Into<VmIndex>, number: u32) -> Result<()> {
        let idx = vmindex.into().to_arg();
        let n = number.to_string();
        self.run(&["clone", "--vmindex", &idx, "--number", &n])
            .await?;
        Ok(())
    }

    pub async fn delete(&self, vmindex: impl Into<VmIndex>) -> Result<()> {
        let idx = vmindex.into().to_arg();
        self.run(&["delete", "--vmindex", &idx]).await?;
        Ok(())
    }

    pub async fn rename(&self, index: SlotIndex, name: &str) -> Result<()> {
        let i = index.to_string();
        self.run(&["rename", "--vmindex", &i, "--name", name])
            .await?;
        Ok(())
    }

    pub async fn sh(&self, index: SlotIndex, cmd: &str) -> Result<String> {
        let i = index.to_string();
        self.run_text(&["sh", "--vmindex", &i, "--cmd", cmd]).await
    }

    pub async fn adb(&self, index: SlotIndex, cmd: &str) -> Result<String> {
        let i = index.to_string();
        self.run_text(&["adb", "--vmindex", &i, "--cmd", cmd]).await
    }

    pub async fn write_file(
        &self,
        index: SlotIndex,
        remote_path: &str,
        content: &[u8],
    ) -> Result<()> {
        const CMD_BUDGET: usize = 28_000;
        for cmd in Self::write_file_cmds(remote_path, content, CMD_BUDGET) {
            self.sh(index, &cmd).await?;
        }
        Ok(())
    }

    fn write_file_cmds(remote_path: &str, content: &[u8], budget: usize) -> Vec<String> {
        use base64::prelude::*;
        let encoded = BASE64_STANDARD.encode(content);
        let target = shell_quote(remote_path);
        let one_shot = format!("echo {encoded} | base64 -d > {target}");
        if one_shot.len() <= budget {
            return vec![one_shot];
        }
        let tmp = shell_quote(&format!("{remote_path}.mumucli_b64"));
        let chunk_len = budget.saturating_sub(tmp.len() + 16).max(1);
        let mut cmds = Vec::new();
        let mut first = true;
        for chunk in encoded.as_bytes().chunks(chunk_len) {
            let chunk = std::str::from_utf8(chunk).expect("base64 output is ascii");
            let redir = if first { ">" } else { ">>" };
            cmds.push(format!("echo {chunk} {redir} {tmp}"));
            first = false;
        }
        cmds.push(format!("base64 -d {tmp} > {target} && rm -f {tmp}"));
        cmds
    }

    pub fn find_adb(&self) -> Option<PathBuf> {
        let mumu_dir = self.exe.parent()?.parent()?;
        let nx_device = mumu_dir.join("nx_device");
        for entry in std::fs::read_dir(&nx_device).ok()?.flatten() {
            let candidate = entry.path().join("shell").join("adb.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }
        None
    }

    pub async fn simulate(
        &self,
        vmindex: impl Into<VmIndex>,
        key: SimuKey,
        value: Option<&str>,
    ) -> Result<()> {
        let idx = vmindex.into().to_arg();
        let v = value.unwrap_or("__null__");
        self.run(&[
            "simulation",
            "--vmindex",
            &idx,
            "--simu_key",
            key.as_str(),
            "--simu_value",
            v,
        ])
        .await?;
        Ok(())
    }

    async fn ensure_adb_ready(&self, adb: &Path, serial: &str) -> Result<()> {
        const READY_TIMEOUT: Duration = Duration::from_secs(20);
        const POLL: Duration = Duration::from_secs(1);

        let _ = Command::new(adb).args(["connect", serial]).output().await?;
        let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
        let mut redialed = false;
        loop {
            let out = Command::new(adb)
                .args(["-s", serial, "get-state"])
                .output()
                .await?;
            let last = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout).trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            );
            if last == "device" {
                return Ok(());
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(MumuError::AdbDeviceNotReady {
                    serial: serial.to_string(),
                    secs: READY_TIMEOUT.as_secs(),
                    last,
                });
            }
            if !redialed && last.contains("offline") {
                let _ = Command::new(adb)
                    .args(["disconnect", serial])
                    .output()
                    .await;
                let _ = Command::new(adb).args(["connect", serial]).output().await;
                redialed = true;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    pub async fn install_apk(&self, index: SlotIndex, apk_path: &Path) -> Result<()> {
        let info = self.info_one(index).await?;
        let (Some(host), Some(port)) = (info.adb_host_ip, info.adb_port) else {
            return Err(MumuError::AdbEndpointUnavailable);
        };
        let adb = self.find_adb().ok_or(MumuError::AdbExeNotFound)?;
        let serial = format!("{host}:{port}");
        self.ensure_adb_ready(&adb, &serial).await?;
        let path_str = apk_path.to_string_lossy();

        let out = Command::new(&adb)
            .args(["-s", &serial, "install", "-r", &path_str])
            .output()
            .await?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        if out.status.success() && stdout.contains("Success") {
            Ok(())
        } else {
            Err(MumuError::InstallFailed(format!("{stdout}{stderr}")))
        }
    }

    pub async fn pull(&self, index: SlotIndex, remote: &str, local: &Path) -> Result<()> {
        let info = self.info_one(index).await?;
        let (Some(host), Some(port)) = (info.adb_host_ip, info.adb_port) else {
            return Err(MumuError::AdbEndpointUnavailable);
        };
        let adb = self.find_adb().ok_or(MumuError::AdbExeNotFound)?;
        let serial = format!("{host}:{port}");
        self.ensure_adb_ready(&adb, &serial).await?;
        let local_str = local.to_string_lossy();

        let out = Command::new(&adb)
            .args(["-s", &serial, "pull", remote, &local_str])
            .output()
            .await?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        if out.status.success() {
            Ok(())
        } else {
            Err(MumuError::PullFailed(format!("{stdout}{stderr}")))
        }
    }

    pub async fn sort(&self) -> Result<()> {
        self.run(&["sort"]).await?;
        Ok(())
    }

    pub async fn import(&self, path: &Path) -> Result<()> {
        let p = path.to_string_lossy();
        self.run(&["import", "--path", &p, "--number", "1"]).await?;
        Ok(())
    }

    pub async fn export(
        &self,
        vmindex: impl Into<VmIndex>,
        dir: &Path,
        name: Option<&str>,
        zip: bool,
    ) -> Result<()> {
        let idx = vmindex.into().to_arg();
        let d = dir.to_string_lossy();
        let mut args = vec!["export", "--vmindex", &idx, "--dir", &d];
        if let Some(n) = name {
            args.extend_from_slice(&["--name", n]);
        }
        if zip {
            args.push("--zip");
        }
        self.run(&args).await?;
        Ok(())
    }

    pub async fn setting_set(
        &self,
        vmindex: impl Into<VmIndex>,
        pairs: &[(&str, &str)],
    ) -> Result<()> {
        let idx = vmindex.into().to_arg();
        let mut args = vec!["setting", "--vmindex", &idx];
        for (k, v) in pairs {
            args.extend_from_slice(&["--key", k, "--value", v]);
        }
        self.run(&args).await?;
        Ok(())
    }

    pub async fn setting_from_file(&self, vmindex: impl Into<VmIndex>, path: &Path) -> Result<()> {
        let idx = vmindex.into().to_arg();
        let p = path.to_string_lossy();
        self.run(&["setting", "--vmindex", &idx, "--path", &p])
            .await?;
        Ok(())
    }

    pub async fn setting_all_writable(&self, vmindex: impl Into<VmIndex>) -> Result<String> {
        let idx = vmindex.into().to_arg();
        self.run_text(&["setting", "--vmindex", &idx, "--all_writable"])
            .await
    }

    pub async fn setting_apply(
        &self,
        vmindex: impl Into<VmIndex>,
        settings: &[Setting],
    ) -> Result<()> {
        let pairs: Vec<(&'static str, String)> = settings.iter().map(|s| s.as_pair()).collect();
        let str_pairs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.setting_set(vmindex, &str_pairs).await
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn parse_info_output(raw: &str) -> Result<BTreeMap<SlotIndex, PlayerInfo>> {
    if let Ok(map) = serde_json::from_str::<std::collections::HashMap<String, PlayerInfo>>(raw) {
        return Ok(map
            .into_iter()
            .filter_map(|(k, v)| k.parse::<SlotIndex>().ok().map(|i| (i, v)))
            .collect());
    }
    let one: PlayerInfo = serde_json::from_str(raw)?;
    let Ok(i) = one.index.parse::<SlotIndex>() else {
        return Err(MumuError::NonZeroExit {
            code: None,
            stderr: format!("info returned unparseable index {:?}", one.index),
        });
    };
    Ok(BTreeMap::from([(i, one)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SINGLE_RAW: &str = r#"{
  "index": "0",
  "name": "player-0",
  "is_main": true,
  "error_code": 0,
  "disk_size_bytes": 4067478846,
  "created_timestamp": 1782734046011375,
  "is_android_started": false,
  "is_process_started": false,
  "hyperv_enabled": true
}"#;

    #[test]
    fn single_instance_bare_object_parses() {
        let map = parse_info_output(SINGLE_RAW).expect("bare object must parse");
        assert_eq!(map.len(), 1);
        assert_eq!(map[&SlotIndex::new(0)].name, "player-0");
    }

    #[test]
    fn multi_instance_keyed_map_parses() {
        let raw = format!(r#"{{ "0": {SINGLE_RAW}, "3": {SINGLE_RAW} }}"#);
        let map = parse_info_output(&raw).expect("keyed map must parse");
        assert_eq!(
            map.keys().copied().collect::<Vec<_>>(),
            vec![SlotIndex::new(0), SlotIndex::new(3)]
        );
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(parse_info_output("not json").is_err());
    }

    #[test]
    fn write_file_small_stays_single_command() {
        let cmds = MumuCli::write_file_cmds("/storage/emulated/0/dir/x", b"hello world", 28_000);
        assert_eq!(cmds.len(), 1);
        assert!(cmds[0].starts_with("echo "));
        assert!(cmds[0].ends_with("| base64 -d > '/storage/emulated/0/dir/x'"));
    }

    #[cfg(unix)]
    #[test]
    fn write_file_shell_round_trip_preserves_paths_and_bytes() {
        struct TempDir(PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let dir = TempDir(std::env::temp_dir().join(format!(
            "mumu-cli-write-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )));
        std::fs::create_dir(&dir.0).unwrap();
        let large: Vec<u8> = (0..80_000u32).map(|i| (i % 251) as u8).collect();
        let contents: [&[u8]; 3] = [b"", b"hello\0world\n", &large];
        let names = [
            "plain.bin",
            "file with spaces.bin",
            "it's quoted.bin",
            "literal;$HOME`echo unexpected`\n.bin",
        ];
        let base64_function = r#"base64() {
    if [ "$#" -eq 2 ]; then
        command base64 -d < "$2"
    else
        command base64 "$@"
    fi
}
"#;
        for name in names {
            let path = dir.0.join(name);
            let path = path.to_str().unwrap();
            for content in contents {
                let cmds = MumuCli::write_file_cmds(path, content, 28_000);
                let mut script = format!("set -e\n{base64_function}");
                for cmd in cmds {
                    assert!(cmd.len() <= 28_000, "command exceeds budget");
                    script.push_str(&cmd);
                    script.push('\n');
                }
                let output = std::process::Command::new("/bin/sh")
                    .args(["-c", &script])
                    .output()
                    .unwrap();
                assert!(
                    output.status.success(),
                    "write failed for {name:?}: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
                assert_eq!(std::fs::read(path).unwrap(), content, "path: {name:?}");
                assert!(
                    !Path::new(&format!("{path}.mumucli_b64")).exists(),
                    "encoded temporary file remains"
                );
            }
        }
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), names.len());
    }

    #[test]
    fn write_file_large_chunks_reconstruct_content() {
        use base64::prelude::*;
        let content: Vec<u8> = (0..80_000u32)
            .map(|i| (i.wrapping_mul(31) % 251) as u8)
            .collect();
        let budget = 28_000;
        let path = "/storage/emulated/0/dir/big.bin";
        let cmds = MumuCli::write_file_cmds(path, &content, budget);

        assert!(cmds.len() > 2, "large content must chunk");
        for c in &cmds {
            assert!(
                c.len() <= budget,
                "command exceeds budget: {} > {budget}",
                c.len()
            );
        }

        let (decode_cmd, echo_cmds) = cmds.split_last().unwrap();
        let mut b64 = String::new();
        for (i, c) in echo_cmds.iter().enumerate() {
            let parts: Vec<&str> = c.split(' ').collect();
            assert_eq!(parts[0], "echo");
            assert_eq!(
                parts[2],
                if i == 0 { ">" } else { ">>" },
                "wrong redirect on chunk {i}"
            );
            b64.push_str(parts[1]);
        }
        assert!(decode_cmd.starts_with("base64 -d "));
        assert!(decode_cmd.contains(&format!("> '{path}'")));

        let decoded = BASE64_STANDARD
            .decode(b64.as_bytes())
            .expect("reassembled base64 must decode");
        assert_eq!(
            decoded, content,
            "chunked write must reconstruct the original bytes"
        );
    }
}
