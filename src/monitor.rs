use crate::state::{AccountRuntime, GlobalTelemetry};
use std::collections::{HashMap, HashSet, VecDeque};
use std::mem::size_of;
use std::time::Instant;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GetActiveProcessorCount, GetCurrentProcessId, GetProcessTimes, OpenProcess,
    ALL_PROCESSOR_GROUPS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA, PROCESS_VM_READ,
};

/// Classification of a WebView2 subprocess reported by the WebView2 runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebViewProcKind {
    Browser,
    Renderer,
    Gpu,
    Utility,
    Other,
}

impl WebViewProcKind {
    /// Higher rank wins if the same PID is seen from multiple discovery sources.
    fn priority(self) -> u8 {
        match self {
            Self::Renderer => 5,
            Self::Gpu => 4,
            Self::Browser => 3,
            Self::Utility => 2,
            Self::Other => 1,
        }
    }
}

/// Minimal metadata for a single WebView2 process.
#[derive(Debug, Clone)]
pub struct WebViewProcInfo {
    pub pid: u32,
    pub kind: WebViewProcKind,
}

/// Decoupled snapshot of WebView2 process topology passed from the WebView layer.
#[derive(Debug, Clone, Default)]
pub struct WebViewProcessSnapshot {
    pub browser_pid: Option<u32>,
    pub processes: Vec<WebViewProcInfo>,
    /// Maps WebView2 FrameId -> Renderer PID.
    pub frame_pid_map: HashMap<u32, u32>,
    /// Live FrameId per account_id read from `ICoreWebView2_20::FrameId` on each tick.
    pub account_frame_ids: HashMap<String, u32>,
    /// Live URL per account_id read from `ICoreWebView2::Source` on each tick.
    pub account_sources: HashMap<String, String>,
    /// Main-frame `(pid, source_url)` pairs discovered via `GetProcessExtendedInfos`.
    pub main_frame_renderers: Vec<(u32, String)>,
}

/// RAII wrapper ensuring Win32 `HANDLE` values are always closed.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ProcMetrics {
    kind: WebViewProcKind,
    ws_mb: f32,
    private_mb: f32,
    cpu_pct: f32,
}

/// Samples real per-process memory and CPU telemetry for the app shell and WebView2 tree.
pub struct ProcessMonitor {
    prev_cpu: HashMap<u32, (u64, Instant)>,
    logical_cpus: f64,
    last_tree_scan: Option<Instant>,
    cached_descendants: Vec<u32>,
}

impl Default for ProcessMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessMonitor {
    /// Creates a new `ProcessMonitor` calibrated to the host logical CPU count.
    pub fn new() -> Self {
        let count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
        let logical_cpus = if count > 0 {
            count as f64
        } else {
            std::thread::available_parallelism()
                .map(|n| n.get() as f64)
                .unwrap_or(1.0)
        }
        .max(1.0);

        Self {
            prev_cpu: HashMap::new(),
            logical_cpus,
            last_tree_scan: None,
            cached_descendants: Vec::new(),
        }
    }

    /// Samples the app shell and WebView2 processes, updating active `AccountRuntime` entries
    /// and returning aggregated `GlobalTelemetry`.
    pub fn update(
        &mut self,
        accounts: &mut [AccountRuntime],
        snapshot: &WebViewProcessSnapshot,
    ) -> GlobalTelemetry {
        let now = Instant::now();
        let mut seen_pids = HashSet::new();

        // Measure the IdleNav host process itself.
        let self_pid = unsafe { GetCurrentProcessId() };
        seen_pids.insert(self_pid);
        let (app_shell_mb, _, app_cpu_pct) = self
            .sample_pid(self_pid, now)
            .unwrap_or((0.0, 0.0, 0.0));

        // Merge WebView2-reported processes, frame-mapped renderers, and ToolHelp32 descendants.
        let mut kind_by_pid: HashMap<u32, WebViewProcKind> = HashMap::new();
        if let Some(browser_pid) = snapshot.browser_pid {
            kind_by_pid.insert(browser_pid, WebViewProcKind::Browser);
        }
        for info in &snapshot.processes {
            merge_proc_kind(&mut kind_by_pid, info.pid, info.kind);
        }
        for &renderer_pid in snapshot.frame_pid_map.values() {
            merge_proc_kind(&mut kind_by_pid, renderer_pid, WebViewProcKind::Renderer);
        }
        if let Some(browser_pid) = snapshot.browser_pid {
            let needs_scan = self
                .last_tree_scan
                .map_or(true, |t| now.saturating_duration_since(t).as_secs() >= 5);
            if needs_scan {
                self.cached_descendants = discover_descendant_pids(browser_pid);
                self.last_tree_scan = Some(now);
            }
            for &desc_pid in &self.cached_descendants {
                merge_proc_kind(&mut kind_by_pid, desc_pid, WebViewProcKind::Other);
            }
        }
        // Avoid double-counting the host shell if it ever appeared in the map.
        kind_by_pid.remove(&self_pid);

        let mut measured: HashMap<u32, ProcMetrics> = HashMap::with_capacity(kind_by_pid.len());
        let mut gpu_mb = 0.0_f32;
        let mut shared_webview_mb = 0.0_f32;
        let mut webview_ram_mb = 0.0_f32;
        let mut webview_cpu_pct = 0.0_f32;

        for (pid, kind) in kind_by_pid {
            seen_pids.insert(pid);
            let (ws_mb, private_mb, cpu_pct) =
                self.sample_pid(pid, now).unwrap_or((0.0, 0.0, 0.0));

            webview_ram_mb += ws_mb;
            webview_cpu_pct += cpu_pct;

            match kind {
                WebViewProcKind::Gpu => gpu_mb += ws_mb,
                WebViewProcKind::Browser | WebViewProcKind::Utility | WebViewProcKind::Other => {
                    shared_webview_mb += ws_mb;
                }
                WebViewProcKind::Renderer => {}
            }

            measured.insert(
                pid,
                ProcMetrics {
                    kind,
                    ws_mb,
                    private_mb,
                    cpu_pct,
                },
            );
        }

        // Prune exited PIDs from the CPU baseline cache.
        self.prev_cpu.retain(|pid, _| seen_pids.contains(pid));

        // Update per-account metrics in two passes so exact FrameId matches claim PIDs first.
        let mut claimed_pids: HashSet<u32> = HashSet::new();
        let mut assigned_pid_by_idx: Vec<Option<u32>> = vec![None; accounts.len()];

        // Pass 1: Tier 1 exact live FrameId -> PID match.
        for (idx, acc) in accounts.iter_mut().enumerate() {
            if !acc.status.is_active() {
                acc.ram_ws_mb = 0.0;
                acc.ram_private_mb = 0.0;
                acc.cpu_pct = 0.0;
                acc.renderer_pid = None;
                continue;
            }

            if let Some(live_fid) = snapshot
                .account_frame_ids
                .get(&acc.config.id)
                .copied()
                .filter(|&fid| fid != 0)
            {
                acc.frame_id = Some(live_fid);
            }

            if let Some(fid) = acc.frame_id {
                if let Some(&pid) = snapshot.frame_pid_map.get(&fid) {
                    if measured.contains_key(&pid) {
                        claimed_pids.insert(pid);
                        assigned_pid_by_idx[idx] = Some(pid);
                    }
                }
            }
        }

        // Pass 2: Tier 2 (URL/Source host match) and Tier 3 (unclaimed Renderer fallback).
        for (idx, acc) in accounts.iter_mut().enumerate() {
            if !acc.status.is_active() {
                continue;
            }
            if assigned_pid_by_idx[idx].is_none() {
                let target_url = snapshot
                    .account_sources
                    .get(&acc.config.id)
                    .map(String::as_str)
                    .unwrap_or(&acc.config.url);
                let fallback_pid = find_fallback_renderer_pid(
                    target_url,
                    &snapshot.main_frame_renderers,
                    &measured,
                    &claimed_pids,
                );
                if let Some(pid) = fallback_pid {
                    claimed_pids.insert(pid);
                    assigned_pid_by_idx[idx] = Some(pid);
                }
            }

            acc.renderer_pid = assigned_pid_by_idx[idx];
            if let Some(pid) = acc.renderer_pid {
                if let Some(metrics) = measured.get(&pid) {
                    let _ = metrics.kind;
                    acc.ram_ws_mb = metrics.ws_mb;
                    acc.ram_private_mb = metrics.private_mb;
                    acc.cpu_pct = metrics.cpu_pct;
                    acc.push_sample(acc.ram_ws_mb, acc.cpu_pct);
                    continue;
                }
            }

            acc.ram_ws_mb = 0.0;
            acc.ram_private_mb = 0.0;
            acc.cpu_pct = 0.0;
        }

        GlobalTelemetry {
            app_shell_mb,
            gpu_mb,
            shared_webview_mb,
            total_ram_mb: app_shell_mb + webview_ram_mb,
            total_cpu_pct: app_cpu_pct + webview_cpu_pct,
            process_count: 1 + measured.len(),
        }
    }

    fn sample_pid(&mut self, pid: u32, now: Instant) -> Option<(f32, f32, f32)> {
        if pid == 0 {
            return None;
        }

        let handle = open_process_for_query(pid)?;
        let (ws_mb, private_mb) = query_process_memory(handle.0).unwrap_or((0.0, 0.0));

        let cpu_pct = if let Some(curr_100ns) = query_process_cpu_100ns(handle.0) {
            let pct = match self.prev_cpu.get(&pid) {
                Some(&(prev_100ns, prev_instant)) => {
                    let elapsed_secs = now.saturating_duration_since(prev_instant).as_secs_f64();
                    compute_cpu_percent(prev_100ns, curr_100ns, elapsed_secs, self.logical_cpus)
                }
                None => 0.0,
            };
            self.prev_cpu.insert(pid, (curr_100ns, now));
            pct
        } else {
            0.0
        };

        Some((ws_mb, private_mb, cpu_pct))
    }

    /// Trims idle working set memory pages from the IdleNav host process and all known
    /// WebView2 subprocesses via `K32EmptyWorkingSet`, without reloading tabs.
    pub fn trim_working_sets(&self, snapshot: &WebViewProcessSnapshot) -> usize {
        let mut pids = HashSet::new();
        pids.insert(unsafe { GetCurrentProcessId() });
        if let Some(bpid) = snapshot.browser_pid {
            if bpid != 0 {
                pids.insert(bpid);
            }
        }
        for proc_info in &snapshot.processes {
            if proc_info.pid != 0 {
                pids.insert(proc_info.pid);
            }
        }
        for &pid in &self.cached_descendants {
            if pid != 0 {
                pids.insert(pid);
            }
        }

        let mut trimmed = 0usize;
        for pid in pids {
            if let Ok(handle) = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
                    false,
                    pid,
                )
            } {
                let owned = OwnedHandle(handle);
                if unsafe { K32EmptyWorkingSet(owned.0).as_bool() } {
                    trimmed += 1;
                }
            }
        }
        trimmed
    }
}

fn merge_proc_kind(map: &mut HashMap<u32, WebViewProcKind>, pid: u32, kind: WebViewProcKind) {
    if pid == 0 {
        return;
    }
    map.entry(pid)
        .and_modify(|existing| {
            if kind.priority() > existing.priority() {
                *existing = kind;
            }
        })
        .or_insert(kind);
}

fn extract_url_host(url: &str) -> &str {
    let without_scheme = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(url);
    without_scheme
        .split(&['/', '?', '#'][..])
        .next()
        .unwrap_or("")
}

fn find_fallback_renderer_pid(
    target_url: &str,
    main_frame_renderers: &[(u32, String)],
    measured: &HashMap<u32, ProcMetrics>,
    claimed_pids: &HashSet<u32>,
) -> Option<u32> {
    let target_host = extract_url_host(target_url);
    if !target_host.is_empty() {
        // Tier 2: unclaimed renderer whose main-frame source URL matches the account host.
        if let Some((pid, _)) = main_frame_renderers.iter().find(|(pid, src)| {
            !claimed_pids.contains(pid)
                && measured.contains_key(pid)
                && extract_url_host(src).eq_ignore_ascii_case(target_host)
        }) {
            return Some(*pid);
        }
    }

    // Tier 3: largest-WorkingSet unclaimed WebView2 Renderer process.
    measured
        .iter()
        .filter(|(pid, m)| m.kind == WebViewProcKind::Renderer && !claimed_pids.contains(pid))
        .max_by(|(_, a), (_, b)| a.ws_mb.total_cmp(&b.ws_mb))
        .map(|(pid, _)| *pid)
}

fn open_process_for_query(pid: u32) -> Option<OwnedHandle> {
    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            false,
            pid,
        )
        .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
    }
    .ok()?;

    if handle.is_invalid() {
        None
    } else {
        Some(OwnedHandle(handle))
    }
}

fn query_process_memory(handle: HANDLE) -> Option<(f32, f32)> {
    let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };

    let ok = unsafe {
        K32GetProcessMemoryInfo(
            handle,
            (&mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )
    };
    if !ok.as_bool() {
        return None;
    }

    const BYTES_PER_MB: f32 = 1024.0 * 1024.0;
    let ws_mb = pmc.WorkingSetSize as f32 / BYTES_PER_MB;
    let private_mb = pmc.PrivateUsage as f32 / BYTES_PER_MB;
    Some((ws_mb, private_mb))
}

fn query_process_cpu_100ns(handle: HANDLE) -> Option<u64> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();

    unsafe {
        GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user).ok()?;
    }

    Some(filetime_to_u64(kernel).saturating_add(filetime_to_u64(user)))
}

#[inline]
fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

/// Walks the ToolHelp32 process snapshot and returns all descendant PIDs of `root_pid`.
fn discover_descendant_pids(root_pid: u32) -> Vec<u32> {
    let snap = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
        Ok(h) if !h.is_invalid() => OwnedHandle(h),
        _ => return Vec::new(),
    };

    let mut children_by_parent: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    if unsafe { Process32FirstW(snap.0, &mut entry) }.is_err() {
        return Vec::new();
    }

    loop {
        if entry.th32ProcessID != 0 {
            children_by_parent
                .entry(entry.th32ParentProcessID)
                .or_default()
                .push(entry.th32ProcessID);
        }
        if unsafe { Process32NextW(snap.0, &mut entry) }.is_err() {
            break;
        }
    }

    let mut descendants = Vec::new();
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    visited.insert(root_pid);
    queue.push_back(root_pid);

    while let Some(parent) = queue.pop_front() {
        if let Some(children) = children_by_parent.get(&parent) {
            for &child in children {
                if visited.insert(child) {
                    descendants.push(child);
                    queue.push_back(child);
                }
            }
        }
    }

    descendants
}

/// Computes normalized CPU usage percentage in `0.0..=100.0` from two 100ns FILETIME samples.
pub fn compute_cpu_percent(
    prev_100ns: u64,
    curr_100ns: u64,
    elapsed_secs: f64,
    logical_cpus: f64,
) -> f32 {
    if curr_100ns <= prev_100ns
        || !elapsed_secs.is_finite()
        || !logical_cpus.is_finite()
        || elapsed_secs <= 0.0
        || logical_cpus <= 0.0
    {
        return 0.0;
    }

    let delta_secs = (curr_100ns - prev_100ns) as f64 / 10_000_000.0;
    let pct = (delta_secs / (elapsed_secs * logical_cpus)) * 100.0;
    pct.clamp(0.0, 100.0) as f32
}

/// Formats a memory amount in MB as `"477 MB"` under 1024 MB or `"1.35 GB"` at >= 1024 MB.
pub fn format_memory_mb(mb: f32) -> String {
    let safe_mb = if mb.is_finite() && mb > 0.0 { mb } else { 0.0 };
    if safe_mb >= 1024.0 {
        format!("{:.2} GB", safe_mb / 1024.0)
    } else {
        format!("{:.0} MB", safe_mb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AccountConfig;
    use crate::state::{AccountStatus, MAX_TELEMETRY_SAMPLES};

    #[test]
    fn compute_cpu_percent_calculates_normalized_usage() {
        // 1.0s CPU time over 2.0s wall time on 4 logical CPUs => 12.5%
        let pct = compute_cpu_percent(10_000_000, 20_000_000, 2.0, 4.0);
        assert!((pct - 12.5).abs() < 0.01);

        // Full saturation across 8 logical CPUs over 1.0s => 100%
        let saturated = compute_cpu_percent(0, 80_000_000, 1.0, 8.0);
        assert!((saturated - 100.0).abs() < 0.01);
    }

    #[test]
    fn compute_cpu_percent_handles_invalid_and_non_monotonic_inputs() {
        assert_eq!(compute_cpu_percent(500, 500, 1.0, 4.0), 0.0);
        assert_eq!(compute_cpu_percent(600, 500, 1.0, 4.0), 0.0);
        assert_eq!(compute_cpu_percent(0, 10_000, 0.0, 4.0), 0.0);
        assert_eq!(compute_cpu_percent(0, 10_000, -1.0, 4.0), 0.0);
        assert_eq!(compute_cpu_percent(0, 10_000, 1.0, 0.0), 0.0);
        assert_eq!(compute_cpu_percent(0, 10_000, f64::NAN, 4.0), 0.0);
        // Overshoot above 100% due to timer jitter is clamped to 100.0.
        assert_eq!(compute_cpu_percent(0, 50_000_000, 1.0, 1.0), 100.0);
    }

    #[test]
    fn format_memory_mb_switches_between_mb_and_gb() {
        assert_eq!(format_memory_mb(0.0), "0 MB");
        assert_eq!(format_memory_mb(-15.0), "0 MB");
        assert_eq!(format_memory_mb(f32::NAN), "0 MB");
        assert_eq!(format_memory_mb(477.4), "477 MB");
        assert_eq!(format_memory_mb(1023.4), "1023 MB");
        assert_eq!(format_memory_mb(1024.0), "1.00 GB");
        assert_eq!(format_memory_mb(1382.4), "1.35 GB");
    }

    #[test]
    fn account_runtime_push_sample_caps_ring_buffer() {
        let mut rt = AccountRuntime::from_config(AccountConfig::new(
            "Farm01",
            "https://blockidle.io",
            "Principal",
        ));

        for i in 0..(MAX_TELEMETRY_SAMPLES + 25) {
            rt.push_sample(100.0 + i as f32, (i % 100) as f32);
        }

        assert_eq!(rt.samples.len(), MAX_TELEMETRY_SAMPLES);
        // First 25 samples should have been evicted.
        assert!((rt.samples.front().unwrap().ram_mb - 125.0).abs() < 0.001);
        let expected_last = 100.0 + (MAX_TELEMETRY_SAMPLES + 24) as f32;
        assert!((rt.samples.back().unwrap().ram_mb - expected_last).abs() < 0.001);
    }

    #[test]
    fn update_resets_offline_accounts_and_measures_host_process() {
        let mut monitor = ProcessMonitor::new();
        let mut offline = AccountRuntime::from_config(AccountConfig::new(
            "OfflineAcc",
            "https://blockidle.io",
            "Principal",
        ));
        offline.ram_ws_mb = 250.0;
        offline.ram_private_mb = 200.0;
        offline.cpu_pct = 12.0;
        offline.renderer_pid = Some(999_999);
        offline.status = AccountStatus::Offline;

        let mut active_unmapped = AccountRuntime::from_config(AccountConfig::new(
            "ActiveAcc",
            "https://blockidle.io",
            "Principal",
        ));
        active_unmapped.status = AccountStatus::Online;
        active_unmapped.frame_id = Some(42);

        let mut accounts = [offline, active_unmapped];
        let snapshot = WebViewProcessSnapshot::default();
        let telemetry = monitor.update(&mut accounts, &snapshot);

        assert_eq!(accounts[0].ram_ws_mb, 0.0);
        assert_eq!(accounts[0].ram_private_mb, 0.0);
        assert_eq!(accounts[0].cpu_pct, 0.0);
        assert_eq!(accounts[0].renderer_pid, None);

        assert_eq!(accounts[1].ram_ws_mb, 0.0);
        assert_eq!(telemetry.process_count, 1);
        assert!(telemetry.app_shell_mb > 0.0);
        assert!(telemetry.total_ram_mb >= telemetry.app_shell_mb);
    }

    fn find_test_non_self_pid() -> u32 {
        let self_pid = unsafe { GetCurrentProcessId() };
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.unwrap();
        let snap = OwnedHandle(snap);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if unsafe { Process32FirstW(snap.0, &mut entry) }.is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                if pid != 0 && pid != self_pid {
                    if let Some(h) = open_process_for_query(pid) {
                        if let Some((ws, _)) = query_process_memory(h.0) {
                            if ws > 0.0 {
                                return pid;
                            }
                        }
                    }
                }
                if unsafe { Process32NextW(snap.0, &mut entry) }.is_err() {
                    break;
                }
            }
        }
        panic!("No measurable non-self PID found for test");
    }

    #[test]
    fn update_uses_live_frame_id_override_and_fallback_attribution() {
        let mut monitor = ProcessMonitor::new();
        let test_pid = find_test_non_self_pid();

        let mut acc1 = AccountRuntime::from_config(AccountConfig::new(
            "Account1",
            "https://blockidle.io",
            "Principal",
        ));
        acc1.status = AccountStatus::Online;
        // Stale initial FrameId from pre-navigation about:blank
        acc1.frame_id = Some(1);

        let mut acc2 = AccountRuntime::from_config(AccountConfig::new(
            "Account3",
            "https://blockidle.io",
            "Principal",
        ));
        acc2.status = AccountStatus::Online;
        acc2.frame_id = None;

        let mut snapshot = WebViewProcessSnapshot::default();
        snapshot.processes.push(WebViewProcInfo {
            pid: test_pid,
            kind: WebViewProcKind::Renderer,
        });
        snapshot.frame_pid_map.insert(99, test_pid);
        snapshot
            .account_frame_ids
            .insert(acc1.config.id.clone(), 99);

        let mut accounts = [acc1, acc2];
        let _ = monitor.update(&mut accounts, &snapshot);

        // acc1 updated its stale frame_id 1 -> 99 and claimed test_pid
        assert_eq!(accounts[0].frame_id, Some(99));
        assert_eq!(accounts[0].renderer_pid, Some(test_pid));
        assert!(accounts[0].ram_ws_mb > 0.0);
        assert_eq!(accounts[0].samples.len(), 1);
        // acc2 didn't steal acc1's already-claimed PID
        assert_eq!(accounts[1].renderer_pid, None);

        // Now verify Tier 2/3 fallback when frame_pid_map is empty.
        let mut acc_fallback = AccountRuntime::from_config(AccountConfig::new(
            "Account2",
            "https://blockidle.io",
            "Principal",
        ));
        acc_fallback.status = AccountStatus::Online;

        let mut fallback_snap = WebViewProcessSnapshot::default();
        fallback_snap.processes.push(WebViewProcInfo {
            pid: test_pid,
            kind: WebViewProcKind::Renderer,
        });
        fallback_snap
            .main_frame_renderers
            .push((test_pid, "https://blockidle.io/".to_string()));

        let mut single = [acc_fallback];
        let _ = monitor.update(&mut single, &fallback_snap);
        assert_eq!(single[0].renderer_pid, Some(test_pid));
        assert!(single[0].ram_ws_mb > 0.0);
        assert_eq!(single[0].samples.len(), 1);
    }

    #[test]
    fn trim_working_sets_handles_current_process_safely() {
        let monitor = ProcessMonitor::new();
        let trimmed = monitor.trim_working_sets(&WebViewProcessSnapshot::default());
        assert!(trimmed >= 1);
    }
}
