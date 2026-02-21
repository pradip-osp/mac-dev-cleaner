# 🍏 Mac Dev Cleaner — Safe Edition 🧹

A smart, interactive, and safe developer cache cleaner for macOS. 
It helps reclaim gigabytes of disk space by clearing out unnecessary development caches, logs, and unused tools—without touching Docker or risking your active project files.

## 🚀 Quick Start (No Git Clone Required)

You can download and run the script directly using `curl` without needing to clone the repository:

```bash
curl -O https://raw.githubusercontent.com/pradip-osp/mac-dev-cleaner/main/mac-clean-dev.sh
bash mac-clean-dev.sh
```

*(If your default branch is `master`, replace `main` with `master` in the URL)*

**Alternatively, to clone the repo:**
```bash
git clone https://github.com/pradip-osp/mac-dev-cleaner.git
cd mac-dev-cleaner
bash mac-clean-dev.sh
```

## 🛠 Features

**mac-dev-cleaner** categorizes cleanup tasks into **Safe Actions** and **Optional/Big Actions**. It also displays your free disk space before and after each action so you can see the impact immediately.

### 🟢 Safe Actions (Recommended)
Safe to run anytime. These only remove temporary caches and logs:
- **Node Caches:** Cleans `npm`, `yarn`, and `pnpm` caches, plus `.node-gyp`.
- **Android & Gradle:** Cleans Gradle daemon caches, wrapper dists, and Android Studio temporary logs/caches.
- **Homebrew:** Removes unused dependencies (`brew autoremove`) and old versions (`brew cleanup -s`).
- **macOS Caches:** Safely empties `~/Library/Caches` and `~/Library/Logs`.

### 🟡 Optional / Big Actions (Require Confirmation)
These can free up massive amounts of space (10GB - 40GB+) but might require you to re-download assets later. You will be prompted to confirm before running these:
- **iOS Simulators:** Deletes unavailable runtimes and CoreSimulator caches.
- **AI Tool Caches:** Clears caches for Codeium, Windsurf, and Gemini (You may need to re-login or re-index).
- **Android Emulators (AVDs):** Deletes all virtual devices and `.avd` snapshots.
- **Android SDK Extras:** Removes system images, build tools, and platforms.
- **`node_modules` Sweeper:** Recursively finds and deletes `node_modules` folders under a specific target directory (e.g., your projects folder).

### 🔎 Utilities
- **Large File Detector:** Scans your system for files larger than a specified size (e.g., > 1GB) and lists the top 200 without deleting anything.

## 🖥 Usage

Simply run the script to open the interactive menu:

```bash
bash mac-clean-dev.sh
```

You'll see a menu like this:
```text
Menu
 0. Exit
 1. Run ALL SAFE cleanups (recommended)
 2. Node caches (npm/yarn/pnpm)
 3. Android Studio + Gradle caches
 4. Homebrew cleanup (unused deps + old versions)
 5. macOS user caches/logs (safe)
 6. iOS Simulator cleanup (BIG)  (optional)
 7. AI caches (Codeium/Windsurf/Gemini)  (optional)
 8. Android AVD cleanup (emulators)  (optional)
 9. Android SDK extras cleanup (BIG)  (optional)
10. node_modules cleanup (choose folder)  (optional)
11. Large file detector (> N GB)  (no deletion)
12. Run ALL (SAFE + BIG OPTIONAL) — NO Docker
```

Choose an option by entering its number, and follow the prompts!

## ⚠️ Notes
- **Docker is NOT touched:** Your containers and images are entirely safe.
- It's recommended to **close Xcode, Android Studio, and your IDE (VSCode, Windsurf, etc.)** before running to avoid locked cache files.

## 🤝 Contributing
Pull requests, suggestions, and issue reports are welcome! 

## 📄 License
MIT License
