use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CleanupRequest {
    action: String,
    confirm_big_action: bool,
    target_path: Option<String>,
    min_size_gb: Option<u8>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CleanupResult {
    success: bool,
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StorageScanRequest {
    min_file_size_gb: Option<u64>,
    max_items: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct StorageReport {
    disk: DiskSummary,
    categories: Vec<CategorySummary>,
    large_files: Vec<StorageItem>,
    large_apps: Vec<StorageItem>,
    recommendations: Vec<Recommendation>,
    warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiskSummary {
    mount: String,
    total_bytes: u64,
    /// APFS reports this as active pressure on the mounted system volume, not
    /// a full user-visible accounting of every file on disk.
    used_bytes: u64,
    available_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CategorySummary {
    id: String,
    title: String,
    detail: String,
    size_bytes: u64,
    cleanup_action: Option<String>,
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
struct StorageItem {
    size_bytes: u64,
    path: String,
    name: String,
    kind: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Recommendation {
    id: String,
    title: String,
    detail: String,
    size_bytes: u64,
    priority: String,
    cleanup_action: Option<String>,
    path: Option<String>,
}

#[tauri::command]
async fn run_cleanup(request: CleanupRequest) -> Result<CleanupResult, String> {
    tauri::async_runtime::spawn_blocking(move || run_cleanup_blocking(request))
        .await
        .map_err(|error| format!("Cleanup worker failed: {error}"))?
}

#[tauri::command]
async fn scan_storage(request: StorageScanRequest) -> Result<StorageReport, String> {
    tauri::async_runtime::spawn_blocking(move || scan_storage_blocking(request))
        .await
        .map_err(|error| format!("Storage scan worker failed: {error}"))?
}

fn run_cleanup_blocking(request: CleanupRequest) -> Result<CleanupResult, String> {
    let input = build_script_input(&request)?;
    let script_path = write_temp_script()?;
    let result = execute_script(&script_path, &input);
    let _ = fs::remove_file(&script_path);
    result
}

fn scan_storage_blocking(request: StorageScanRequest) -> Result<StorageReport, String> {
    let home = home_dir()?;
    let max_items = request.max_items.unwrap_or(80).clamp(10, 200);
    let min_file_size = request.min_file_size_gb.unwrap_or(1).clamp(1, 50) * 1024 * 1024 * 1024;
    let mut warnings = Vec::new();

    let disk = disk_summary().unwrap_or_else(|error| {
        warnings.push(error);
        DiskSummary {
            mount: "/".to_string(),
            total_bytes: 0,
            used_bytes: 0,
            available_bytes: 0,
        }
    });

    let mut categories = Vec::new();
    let category_specs = category_specs(&home);
    for spec in category_specs {
        let size = sum_existing_paths(&spec.paths, &mut warnings);
        categories.push(CategorySummary {
            id: spec.id.to_string(),
            title: spec.title.to_string(),
            detail: spec.detail.to_string(),
            size_bytes: size,
            cleanup_action: spec.cleanup_action.map(str::to_string),
        });
    }

    let large_files = scan_large_files(&home, min_file_size, max_items, &mut warnings);
    let large_apps = scan_apps(&home, max_items, &mut warnings);
    let recommendations = build_recommendations(&categories);

    Ok(StorageReport {
        disk,
        categories,
        large_files,
        large_apps,
        recommendations,
        warnings,
    })
}

struct CategorySpec {
    id: &'static str,
    title: &'static str,
    detail: &'static str,
    paths: Vec<PathBuf>,
    cleanup_action: Option<&'static str>,
}

fn category_specs(home: &Path) -> Vec<CategorySpec> {
    vec![
        CategorySpec {
            id: "user_caches",
            title: "User caches",
            detail: "macOS app and developer caches in your Library folder.",
            paths: vec![home.join("Library/Caches")],
            cleanup_action: Some("macos"),
        },
        CategorySpec {
            id: "user_logs",
            title: "User logs",
            detail: "Application logs stored under your user Library.",
            paths: vec![home.join("Library/Logs")],
            cleanup_action: Some("macos"),
        },
        CategorySpec {
            id: "trash",
            title: "Trash",
            detail: "Files currently sitting in your user Trash.",
            paths: vec![home.join(".Trash")],
            cleanup_action: None,
        },
        CategorySpec {
            id: "downloads",
            title: "Downloads",
            detail: "Downloaded files to review manually before deleting.",
            paths: vec![home.join("Downloads")],
            cleanup_action: None,
        },
        CategorySpec {
            id: "xcode_derived",
            title: "Xcode derived data",
            detail: "Build artifacts that Xcode can regenerate.",
            paths: vec![home.join("Library/Developer/Xcode/DerivedData")],
            cleanup_action: None,
        },
        CategorySpec {
            id: "ios_simulators",
            title: "iOS simulator data",
            detail: "Simulator devices, runtimes, and generated cache data.",
            paths: vec![home.join("Library/Developer/CoreSimulator")],
            cleanup_action: Some("ios_simulators"),
        },
        CategorySpec {
            id: "gradle",
            title: "Gradle caches",
            detail: "Gradle caches, daemons, native files, and wrapper distributions.",
            paths: vec![home.join(".gradle")],
            cleanup_action: Some("android_gradle"),
        },
        CategorySpec {
            id: "node_caches",
            title: "Node package caches",
            detail: "npm, yarn, pnpm, node-gyp, and package-manager cache folders.",
            paths: vec![
                home.join(".npm"),
                home.join(".cache/npm"),
                home.join(".yarn/cache"),
                home.join("Library/Caches/Yarn"),
                home.join(".pnpm-store"),
                home.join("Library/Caches/pnpm"),
                home.join(".node-gyp"),
                home.join("Library/Caches/node-gyp"),
            ],
            cleanup_action: Some("node"),
        },
        CategorySpec {
            id: "android_sdk",
            title: "Android SDK",
            detail: "Installed Android SDK platforms, build tools, and system images.",
            paths: vec![home.join("Library/Android/sdk"), home.join("Android/Sdk")],
            cleanup_action: Some("android_sdk"),
        },
    ]
}

fn build_recommendations(categories: &[CategorySummary]) -> Vec<Recommendation> {
    let mut recommendations = Vec::new();

    for category in categories {
        if category.size_bytes < 512 * 1024 * 1024 {
            continue;
        }

        let (priority, title) = if category.size_bytes >= 10 * 1024 * 1024 * 1024 {
            ("High", format!("Review {}", category.title))
        } else if category.cleanup_action.is_some() {
            ("Medium", format!("Clean {}", category.title))
        } else {
            ("Low", format!("Review {}", category.title))
        };

        recommendations.push(Recommendation {
            id: category.id.clone(),
            title,
            detail: category.detail.clone(),
            size_bytes: category.size_bytes,
            priority: priority.to_string(),
            cleanup_action: category.cleanup_action.clone(),
            path: None,
        });
    }

    recommendations.sort_by_key(|recommendation| Reverse(recommendation.size_bytes));
    recommendations
}

fn sum_existing_paths(paths: &[PathBuf], warnings: &mut Vec<String>) -> u64 {
    paths
        .iter()
        .filter(|path| path.exists())
        .map(|path| directory_size(path, warnings))
        .sum()
}

fn directory_size(path: &Path, warnings: &mut Vec<String>) -> u64 {
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];

    while let Some(current) = stack.pop() {
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error) => {
                warnings.push(format!("Could not inspect {}: {error}", current.display()));
                continue;
            }
        };

        if metadata.file_type().is_symlink() {
            continue;
        }

        if metadata.is_file() {
            total += metadata.len();
            continue;
        }

        if !metadata.is_dir() {
            continue;
        }

        let entries = match fs::read_dir(&current) {
            Ok(entries) => entries,
            Err(error) => {
                warnings.push(format!("Could not read {}: {error}", current.display()));
                continue;
            }
        };

        for entry in entries.flatten() {
            stack.push(entry.path());
        }
    }

    total
}

fn scan_large_files(
    home: &Path,
    min_size: u64,
    max_items: usize,
    warnings: &mut Vec<String>,
) -> Vec<StorageItem> {
    let roots = [
        home.join("Desktop"),
        home.join("Documents"),
        home.join("Downloads"),
        home.join("Movies"),
        home.join("Music"),
        home.join("Pictures"),
        home.join("Developer"),
        home.join("Projects"),
    ];
    let mut largest = BinaryHeap::new();

    for root in roots.iter().filter(|path| path.exists()) {
        collect_large_files(root, min_size, max_items, &mut largest, warnings);
    }

    let mut items: Vec<StorageItem> = largest
        .into_sorted_vec()
        .into_iter()
        .map(|Reverse(item)| item)
        .collect();
    items.reverse();
    items
}

fn collect_large_files(
    root: &Path,
    min_size: u64,
    max_items: usize,
    largest: &mut BinaryHeap<Reverse<StorageItem>>,
    warnings: &mut Vec<String>,
) {
    let mut stack = vec![root.to_path_buf()];

    while let Some(current) = stack.pop() {
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };

        if metadata.file_type().is_symlink() {
            continue;
        }

        if metadata.is_file() {
            if metadata.len() >= min_size {
                push_largest(
                    largest,
                    StorageItem {
                        size_bytes: metadata.len(),
                        path: current.display().to_string(),
                        name: file_name(&current),
                        kind: "File".to_string(),
                    },
                    max_items,
                );
            }
            continue;
        }

        if !metadata.is_dir() || should_skip_scan_dir(&current) {
            continue;
        }

        let entries = match fs::read_dir(&current) {
            Ok(entries) => entries,
            Err(error) => {
                warnings.push(format!("Could not scan {}: {error}", current.display()));
                continue;
            }
        };

        for entry in entries.flatten() {
            stack.push(entry.path());
        }
    }
}

fn scan_apps(home: &Path, max_items: usize, warnings: &mut Vec<String>) -> Vec<StorageItem> {
    let roots = [PathBuf::from("/Applications"), home.join("Applications")];
    let mut items = Vec::new();

    for root in roots.iter().filter(|path| path.exists()) {
        let entries = match fs::read_dir(root) {
            Ok(entries) => entries,
            Err(error) => {
                warnings.push(format!("Could not read {}: {error}", root.display()));
                continue;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("app") {
                continue;
            }

            let size = directory_size(&path, warnings);
            items.push(StorageItem {
                size_bytes: size,
                path: path.display().to_string(),
                name: file_name(&path),
                kind: "Application".to_string(),
            });
        }
    }

    items.sort_by_key(|item| Reverse(item.size_bytes));
    items.truncate(max_items);
    items
}

fn push_largest(
    largest: &mut BinaryHeap<Reverse<StorageItem>>,
    item: StorageItem,
    max_items: usize,
) {
    largest.push(Reverse(item));
    if largest.len() > max_items {
        largest.pop();
    }
}

fn should_skip_scan_dir(path: &Path) -> bool {
    let name = file_name(path);
    matches!(
        name.as_str(),
        ".git" | "node_modules" | "Library" | ".Trash" | "target" | "dist" | "build"
    )
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_string()
}

fn disk_summary() -> Result<DiskSummary, String> {
    let output = Command::new("df")
        .args(["-k", "/"])
        .output()
        .map_err(|error| format!("Could not read disk usage: {error}"))?;

    if !output.status.success() {
        return Err("df did not return disk usage successfully.".into());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .nth(1)
        .ok_or("df output did not include a disk row.")?;
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 6 {
        return Err("df output used an unexpected format.".into());
    }

    let total_kb = parts[1]
        .parse::<u64>()
        .map_err(|_| "Could not parse total disk size.".to_string())?;
    let used_kb = parts[2]
        .parse::<u64>()
        .map_err(|_| "Could not parse used disk size.".to_string())?;
    let available_kb = parts[3]
        .parse::<u64>()
        .map_err(|_| "Could not parse available disk size.".to_string())?;

    Ok(DiskSummary {
        mount: parts[5].to_string(),
        total_bytes: total_kb * 1024,
        used_bytes: used_kb * 1024,
        available_bytes: available_kb * 1024,
    })
}

fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("Could not find HOME directory.".into())
}

fn build_script_input(request: &CleanupRequest) -> Result<String, String> {
    let menu_choice = match request.action.as_str() {
        "safe_all" => "1",
        "node" => "2",
        "android_gradle" => "3",
        "homebrew" => "4",
        "macos" => "5",
        "ios_simulators" => require_confirmation("6", request.confirm_big_action)?,
        "ai_caches" => require_confirmation("7", request.confirm_big_action)?,
        "android_avd" => require_confirmation("8", request.confirm_big_action)?,
        "android_sdk" => require_confirmation("9", request.confirm_big_action)?,
        "node_modules" => require_confirmation("10", request.confirm_big_action)?,
        "large_files" => "11",
        "everything" => require_confirmation("12", request.confirm_big_action)?,
        _ => return Err("Unknown cleanup action.".into()),
    };

    let mut input = String::new();
    input.push_str("y\n");
    input.push_str(menu_choice);
    input.push('\n');

    match request.action.as_str() {
        "node_modules" => {
            let path = request
                .target_path
                .as_deref()
                .ok_or("Choose a target folder before running node_modules cleanup.")?;
            validate_target_path(path)?;
            input.push_str(path);
            input.push('\n');
            input.push_str("YES\n");
        }
        "large_files" => {
            let min_size = request.min_size_gb.unwrap_or(1).clamp(1, 99);
            input.push_str(&min_size.to_string());
            input.push('\n');
        }
        "ios_simulators" | "ai_caches" | "android_avd" | "android_sdk" | "everything" => {
            input.push_str("YES\n");
            input.push_str("YES\n");
            input.push_str("YES\n");
            input.push_str("YES\n");
        }
        _ => {}
    }

    input.push('\n');
    input.push_str("0\n");
    Ok(input)
}

fn require_confirmation(choice: &'static str, confirmed: bool) -> Result<&'static str, String> {
    if confirmed {
        Ok(choice)
    } else {
        Err("This cleanup can remove large caches. Enable confirmation first.".into())
    }
}

fn validate_target_path(path: &str) -> Result<(), String> {
    let target = Path::new(path);
    if !target.is_absolute() {
        return Err("Use an absolute folder path for node_modules cleanup.".into());
    }

    let canonical = target
        .canonicalize()
        .map_err(|_| "The selected folder does not exist or cannot be opened.".to_string())?;

    if !canonical.is_dir() {
        return Err("The selected node_modules target must be a folder.".into());
    }

    let forbidden = [Path::new("/"), Path::new("/System"), Path::new("/Library")];
    if forbidden.iter().any(|blocked| canonical == *blocked) {
        return Err("Choose a project folder, not a system-level directory.".into());
    }

    Ok(())
}

fn write_temp_script() -> Result<PathBuf, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "System clock returned an invalid timestamp.".to_string())?
        .as_millis();
    let script_path = std::env::temp_dir().join(format!(
        "mac-dev-cleaner-{}-{}.sh",
        std::process::id(),
        stamp
    ));

    let source_script = cleaner_script_path()?;
    fs::copy(&source_script, &script_path)
        .map_err(|error| format!("Could not prepare cleanup script: {error}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&script_path)
            .map_err(|error| format!("Could not read cleanup script permissions: {error}"))?
            .permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&script_path, permissions)
            .map_err(|error| format!("Could not mark cleanup script executable: {error}"))?;
    }

    Ok(script_path)
}

fn cleaner_script_path() -> Result<PathBuf, String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        manifest_dir.join("../mac-clean-dev.sh"),
        std::env::current_dir()
            .map_err(|error| format!("Could not read current directory: {error}"))?
            .join("mac-clean-dev.sh"),
    ];

    candidates
        .into_iter()
        .find(|path| path.is_file())
        .ok_or("Could not find mac-clean-dev.sh beside the Tauri project.".into())
}

fn execute_script(script_path: &Path, input: &str) -> Result<CleanupResult, String> {
    let mut child = Command::new("bash")
        .arg(script_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start bash: {error}"))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or("Could not open cleanup script input.")?;
    stdin
        .write_all(input.as_bytes())
        .map_err(|error| format!("Could not send cleanup choices: {error}"))?;
    drop(stdin);

    let output = child
        .wait_with_output()
        .map_err(|error| format!("Cleanup script did not finish cleanly: {error}"))?;

    Ok(CleanupResult {
        success: output.status.success(),
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![run_cleanup, scan_storage])
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(action: &str) -> CleanupRequest {
        CleanupRequest {
            action: action.to_string(),
            confirm_big_action: false,
            target_path: None,
            min_size_gb: None,
        }
    }

    #[test]
    fn safe_action_starts_script_runs_choice_pauses_and_exits() {
        let input = build_script_input(&request("node")).expect("input should build");
        assert_eq!(input, "y\n2\n\n0\n");
    }

    #[test]
    fn optional_action_requires_gui_confirmation() {
        let error = build_script_input(&request("ios_simulators")).expect_err("must require confirm");
        assert!(error.contains("Enable confirmation"));
    }

    #[test]
    fn optional_action_sends_script_confirmations() {
        let mut cleanup_request = request("ios_simulators");
        cleanup_request.confirm_big_action = true;

        let input = build_script_input(&cleanup_request).expect("input should build");
        assert_eq!(input, "y\n6\nYES\nYES\nYES\nYES\n\n0\n");
    }

    #[test]
    fn large_file_detector_sends_size() {
        let mut cleanup_request = request("large_files");
        cleanup_request.min_size_gb = Some(9);

        let input = build_script_input(&cleanup_request).expect("input should build");
        assert_eq!(input, "y\n11\n9\n\n0\n");
    }

    #[test]
    fn recommendations_skip_small_categories() {
        let recommendations = build_recommendations(&[CategorySummary {
            id: "tiny".to_string(),
            title: "Tiny".to_string(),
            detail: "Small item".to_string(),
            size_bytes: 128 * 1024 * 1024,
            cleanup_action: Some("node".to_string()),
        }]);

        assert!(recommendations.is_empty());
    }

    #[test]
    fn recommendations_sort_largest_first() {
        let recommendations = build_recommendations(&[
            CategorySummary {
                id: "small".to_string(),
                title: "Small".to_string(),
                detail: "Small item".to_string(),
                size_bytes: 1024 * 1024 * 1024,
                cleanup_action: Some("node".to_string()),
            },
            CategorySummary {
                id: "large".to_string(),
                title: "Large".to_string(),
                detail: "Large item".to_string(),
                size_bytes: 12 * 1024 * 1024 * 1024,
                cleanup_action: None,
            },
        ]);

        assert_eq!(recommendations[0].id, "large");
        assert_eq!(recommendations[0].priority, "High");
    }
}
