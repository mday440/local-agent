//! Guardian: read-only intrusion detection for this PC, the local network and Shiba10G itself.
//! Snapshots come from fixed PowerShell scripts (no model-written code), so they can run
//! without approval. Baselines live in the app's data folder (guardian/).

use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::AppHandle;

const PROCS: &str = "$p=@{}; Get-Process | ForEach-Object { $p[$_.Id]=$_.ProcessName };";

fn script(section: &str) -> Option<String> {
    let s = match section {
        "ports" => format!(
            "{PROCS}
Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Sort-Object LocalAddress,LocalPort -Unique | ForEach-Object {{ 'TCP {{0}}:{{1}} {{2}}' -f $_.LocalAddress,$_.LocalPort,$p[[int]$_.OwningProcess] }}
Get-NetUDPEndpoint -ErrorAction SilentlyContinue | Sort-Object LocalAddress,LocalPort -Unique | ForEach-Object {{ 'UDP {{0}}:{{1}} {{2}}' -f $_.LocalAddress,$_.LocalPort,$p[[int]$_.OwningProcess] }}"
        ),
        "connections" => format!(
            "{PROCS}
Get-NetTCPConnection -State Established -ErrorAction SilentlyContinue | Where-Object {{ $_.RemoteAddress -notin @('127.0.0.1','::1') }} | ForEach-Object {{ '{{0}} -> {{1}}:{{2}}' -f $p[[int]$_.OwningProcess],$_.RemoteAddress,$_.RemotePort }} | Sort-Object -Unique"
        ),
        "processes" => "Get-CimInstance Win32_Process | ForEach-Object { '{0} | {1}' -f $_.Name,$_.ExecutablePath } | Sort-Object -Unique".into(),
        "services" => "Get-CimInstance Win32_Service | Where-Object StartMode -ne 'Disabled' | ForEach-Object { '{0} | {1} | {2} | {3}' -f $_.Name,$_.State,$_.StartMode,$_.PathName } | Sort-Object".into(),
        "tasks" => "Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object State -ne 'Disabled' | ForEach-Object { $a = ($_.Actions | ForEach-Object { \"$($_.Execute) $($_.Arguments)\" }) -join '; '; '{0}{1} | {2}' -f $_.TaskPath,$_.TaskName,$a } | Sort-Object".into(),
        "users" => "Get-LocalUser | ForEach-Object { 'user {0} enabled={1}' -f $_.Name,$_.Enabled }
try { Get-LocalGroupMember -Group Administrators -ErrorAction Stop | ForEach-Object { 'admin {0}' -f $_.Name } } catch { \"admin-list unavailable: $($_.Exception.Message)\" }".into(),
        "startup" => "Get-CimInstance Win32_StartupCommand | ForEach-Object { '{0} | {1} | {2}' -f $_.Name,$_.Command,$_.Location } | Sort-Object".into(),
        "defender" => "try { $s = Get-MpComputerStatus -ErrorAction Stop; \"RealTimeProtection=$($s.RealTimeProtectionEnabled)\"; \"AntivirusEnabled=$($s.AntivirusEnabled)\"; \"TamperProtection=$($s.IsTamperProtected)\"; \"SignatureAgeDays=$($s.AntivirusSignatureAge)\"; \"LastQuickScan=$($s.QuickScanEndTime)\" } catch { \"Defender status unavailable: $($_.Exception.Message)\" }
try { Get-MpThreatDetection -ErrorAction Stop | Sort-Object InitialDetectionTime -Descending | Select-Object -First 20 | ForEach-Object { 'threat {0} id={1} {2}' -f $_.InitialDetectionTime,$_.ThreatID,($_.Resources -join ',') } } catch {}".into(),
        "firewall" => "Get-NetFirewallProfile | ForEach-Object { 'profile {0} enabled={1} default-inbound={2}' -f $_.Name,$_.Enabled,$_.DefaultInboundAction }
Get-NetFirewallRule -Enabled True -Direction Inbound -Action Allow -ErrorAction SilentlyContinue | ForEach-Object { 'allow-in {0}' -f $_.DisplayName } | Sort-Object -Unique".into(),
        "network_devices" => "$ip = Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.PrefixOrigin -in 'Dhcp','Manual' -and $_.IPAddress -notlike '169.254.*' -and $_.InterfaceAlias -notlike '*Loopback*' } | Select-Object -First 1
if ($ip -and $env:SHIBA_SWEEP -eq '1' -and $ip.PrefixLength -ge 24) {
  $base = ($ip.IPAddress -split '\\.')[0..2] -join '.'
  $pings = 1..254 | ForEach-Object { (New-Object System.Net.NetworkInformation.Ping).SendPingAsync(\"$base.$_\", 500) }
  try { [Threading.Tasks.Task]::WaitAll($pings) } catch {}
}
\"this-pc $($ip.IPAddress)/$($ip.PrefixLength) on $($ip.InterfaceAlias)\"
$gw = (Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Select-Object -First 1).NextHop
\"gateway $gw\"
Get-NetNeighbor -AddressFamily IPv4 | Where-Object { $_.State -in 'Reachable','Stale','Delay','Probe','Permanent' -and $_.LinkLayerAddress -and $_.LinkLayerAddress -ne '00-00-00-00-00-00' -and $_.LinkLayerAddress -ne 'FF-FF-FF-FF-FF-FF' -and $_.IPAddress -notlike '22[4-9].*' -and $_.IPAddress -notlike '23[0-9].*' } | ForEach-Object { 'device {0} {1}' -f $_.IPAddress,$_.LinkLayerAddress } | Sort-Object -Unique".into(),
        "events" => "$since = (Get-Date).AddDays(-7)
function Q($log, $ids) {
  try { Get-WinEvent -FilterHashtable @{ LogName = $log; Id = $ids; StartTime = $since } -MaxEvents 200 -ErrorAction Stop | ForEach-Object { '{0:yyyy-MM-dd HH:mm} {1} id={2} {3}' -f $_.TimeCreated,$log,$_.Id,(($_.Message -split \"`n\")[0]).Trim() } }
  catch { if ($_.Exception.Message -notmatch 'No events were found') { \"${log}: couldn't read ($(($_.Exception.Message -split \"`n\")[0]))\" } }
}
Q 'Security' @(4625,4720,4722,4724,4728,4732,4698,1102)
Q 'System' @(7045,104)
Q 'Microsoft-Windows-Windows Defender/Operational' @(1116,1117,5001,5010,5012)".into(),
        _ => return None,
    };
    Some(s)
}

pub const SECTIONS: &[&str] = &[
    "ports", "connections", "processes", "services", "tasks", "users", "startup", "defender", "firewall", "network_devices", "events",
];

async fn powershell(script: &str, sweep: bool) -> Result<String, String> {
    if !cfg!(windows) {
        return Err("Guardian's system checks work on Windows only.".into());
    }
    let mut cmd = tokio::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("SHIBA_SWEEP", if sweep { "1" } else { "0" })
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = tokio::time::timeout(Duration::from_secs(120), cmd.output())
        .await
        .map_err(|_| "The check timed out (120s)".to_string())?
        .map_err(|e| format!("Couldn't run PowerShell: {e}"))?;
    let mut text = String::from_utf8_lossy(&out.stdout).replace('\r', "");
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.trim().is_empty() {
        text.push_str(&format!("\n[warnings]\n{}", err.chars().take(1500).collect::<String>()));
    }
    Ok(text)
}

async fn snapshot(section: &str, sweep: bool) -> Result<String, String> {
    let s = script(section).ok_or_else(|| format!("Unknown section \"{section}\". Use one of: {}", SECTIONS.join(", ")))?;
    powershell(&s, sweep).await
}

fn guardian_dir(app: &AppHandle) -> PathBuf {
    let d = crate::data_dir(app).join("guardian");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Lines that make up a comparable snapshot (warnings and blanks dropped).
fn lines(text: &str) -> Vec<String> {
    text.split("\n[warnings]").next().unwrap_or("").lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

fn truncate(s: String) -> String {
    if s.chars().count() > 20_000 {
        format!("{}\n...[truncated]", s.chars().take(20_000).collect::<String>())
    } else {
        s
    }
}

async fn baseline(app: &AppHandle, section: &str, action: &str) -> Result<String, String> {
    if !SECTIONS.contains(&section) || section == "events" {
        return Err("Baselines work for: ports, connections, processes, services, tasks, users, startup, defender, firewall, network_devices".into());
    }
    let current = snapshot(section, section == "network_devices").await?;
    let file = guardian_dir(app).join(format!("baseline-{section}.txt"));
    let cur = lines(&current);
    if action == "save" || !file.exists() {
        std::fs::write(&file, cur.join("\n")).map_err(|e| e.to_string())?;
        return Ok(format!(
            "{} baseline for {section} with {} entries (this is now the known-good state).",
            if action == "save" { "Saved" } else { "No baseline existed; saved the current state as the" },
            cur.len()
        ));
    }
    let old: Vec<String> = std::fs::read_to_string(&file).unwrap_or_default().lines().map(String::from).collect();
    let old_set: HashSet<&String> = old.iter().collect();
    let cur_set: HashSet<&String> = cur.iter().collect();
    let added: Vec<&String> = cur.iter().filter(|l| !old_set.contains(l)).collect();
    let removed: Vec<&String> = old.iter().filter(|l| !cur_set.contains(l)).collect();
    let saved_at = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default();
    if added.is_empty() && removed.is_empty() {
        return Ok(format!("{section}: no changes since the baseline of {saved_at} ({} entries).", cur.len()));
    }
    let mut out = format!("{section}: changes since the baseline of {saved_at}\n");
    out.push_str(&format!("NEW ({}):\n", added.len()));
    for l in added.iter().take(150) {
        out.push_str(&format!("  + {l}\n"));
    }
    out.push_str(&format!("GONE ({}):\n", removed.len()));
    for l in removed.iter().take(150) {
        out.push_str(&format!("  - {l}\n"));
    }
    out.push_str("If these changes are expected, save a new baseline (action \"save\").");
    Ok(truncate(out))
}

fn sha256_file(p: &std::path::Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// Checks Shiba10G itself: engine exposure, model file integrity, recent agent activity.
async fn ai_audit(app: &AppHandle, rehash: bool) -> Result<String, String> {
    let mut out = String::new();

    // 1. Engines must only listen on this PC.
    out.push_str("== Engine exposure ==\n");
    if cfg!(windows) {
        let s = "Get-NetTCPConnection -State Listen -LocalPort 8089,8090,8091,8092 -ErrorAction SilentlyContinue | ForEach-Object { '{0}:{1}' -f $_.LocalAddress,$_.LocalPort }";
        let res = powershell(s, false).await.unwrap_or_default();
        let ls = lines(&res);
        if ls.is_empty() {
            out.push_str("No engines listening right now.\n");
        }
        for l in ls {
            let local = l.starts_with("127.0.0.1:") || l.starts_with("::1:");
            out.push_str(&format!("{} {l}\n", if local { "OK (this PC only)" } else { "EXPOSED to the network!" }));
        }
    } else {
        out.push_str("Skipped (Windows only).\n");
    }

    // 2. Model files: fingerprints vs. the saved list.
    out.push_str("\n== Model files ==\n");
    let models = crate::models::models_dir(app);
    let store = guardian_dir(app).join("model-hashes.json");
    let mut known: BTreeMap<String, Value> = std::fs::read(&store).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut seen = HashSet::new();
    let entries: Vec<PathBuf> = std::fs::read_dir(&models).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    let mut changed = false;
    for p in entries {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if !(name.ends_with(".gguf") || name.ends_with(".bin")) {
            continue;
        }
        seen.insert(name.clone());
        let meta = std::fs::metadata(&p).map_err(|e| e.to_string())?;
        let size = meta.len();
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let prev = known.get(&name).cloned();
        let same_stamp = prev.as_ref().map(|v| v["size"] == size && v["mtime"] == mtime).unwrap_or(false);
        if same_stamp && !rehash {
            out.push_str(&format!("OK {name} (unchanged size and date)\n"));
            continue;
        }
        let pc = p.clone();
        let hash = tauri::async_runtime::spawn_blocking(move || sha256_file(&pc)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        match prev {
            None => out.push_str(&format!("NEW {name}: fingerprint recorded ({}…)\n", &hash[..16])),
            Some(v) if v["sha256"] == hash => out.push_str(&format!("OK {name} (fingerprint verified)\n")),
            Some(_) => out.push_str(&format!("CHANGED {name}: the file's contents differ from the recorded fingerprint! If you didn't replace this model yourself, treat it as tampered.\n")),
        }
        known.insert(name, serde_json::json!({ "sha256": hash, "size": size, "mtime": mtime }));
        changed = true;
    }
    for gone in known.keys().filter(|k| !seen.contains(*k)).cloned().collect::<Vec<_>>() {
        out.push_str(&format!("MISSING {gone} (was recorded before)\n"));
        known.remove(&gone);
        changed = true;
    }
    if changed {
        let _ = std::fs::write(&store, serde_json::to_vec_pretty(&known).unwrap());
    }

    // 3. Recent agent activity from the tool log.
    out.push_str("\n== Recent agent activity (tool log) ==\n");
    let log = std::fs::read_to_string(crate::tools::log_path(app)).unwrap_or_default();
    let entries: Vec<&str> = log.split("\n\n").filter(|e| e.starts_with('[')).collect();
    let recent = &entries[entries.len().saturating_sub(500)..];
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut denied = Vec::new();
    let mut flagged = Vec::new();
    let suspicious = regex::Regex::new(
        r"(?i)(-enc(odedcommand)?\b|frombase64string|invoke-expression|\biex\b|downloadstring|certutil|bitsadmin|mshta|regsvr32|rundll32|set-mppreference|add-mppreference|netsh\s+advfirewall|reg\s+add|schtasks|new-service|net\s+user|net\s+localgroup|vssadmin|wevtutil\s+cl|cipher\s+/w)",
    )
    .unwrap();
    for e in recent {
        let head = e.lines().next().unwrap_or("");
        let tool = head.split_whitespace().nth(2).unwrap_or("?").to_string();
        *counts.entry(tool.clone()).or_default() += 1;
        if e.contains("DENIED by user") {
            denied.push(head.chars().take(200).collect::<String>());
        }
        if tool == "run_shell" && suspicious.is_match(head) {
            flagged.push(head.chars().take(240).collect::<String>());
        }
    }
    out.push_str(&format!("Last {} tool calls by type: {}\n", recent.len(), counts.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", ")));
    out.push_str(&format!("Denied by the user: {}\n", denied.len()));
    for d in denied.iter().rev().take(10) {
        out.push_str(&format!("  {d}\n"));
    }
    out.push_str(&format!("Shell commands matching attacker techniques: {}\n", flagged.len()));
    for f in flagged.iter().rev().take(15) {
        out.push_str(&format!("  ! {f}\n"));
    }
    Ok(truncate(out))
}

/// Entry point for the Guardian tools (called from run_tool).
pub async fn run(app: &AppHandle, name: &str, args: &Value) -> Result<String, String> {
    match name {
        "system_snapshot" => {
            let section = args.get("section").and_then(|v| v.as_str()).unwrap_or("");
            let sweep = args.get("sweep").and_then(|v| v.as_bool()).unwrap_or(false);
            snapshot(section, sweep).await.map(truncate)
        }
        "security_baseline" => {
            let section = args.get("section").and_then(|v| v.as_str()).unwrap_or("");
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("diff");
            baseline(app, section, action).await
        }
        "ai_audit" => ai_audit(app, args.get("full_rehash").and_then(|v| v.as_bool()).unwrap_or(false)).await,
        _ => Err(format!("Unknown Guardian tool {name}")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_section_has_a_script() {
        for s in super::SECTIONS {
            assert!(super::script(s).is_some(), "{s}");
        }
        assert!(super::script("nope").is_none());
    }
    #[test]
    fn snapshot_lines_drop_warnings() {
        assert_eq!(super::lines("a\n b \n\n[warnings]\nx"), vec!["a", "b"]);
    }
}

#[cfg(test)]
mod export {
    /// Writes each section's script to /tmp/guardian-scripts (used to build a Windows test file).
    #[test]
    #[ignore]
    fn export_scripts() {
        let dir = std::path::Path::new("/tmp/guardian-scripts");
        std::fs::create_dir_all(dir).unwrap();
        for s in super::SECTIONS {
            std::fs::write(dir.join(format!("{s}.ps1")), super::script(s).unwrap()).unwrap();
        }
    }
}
