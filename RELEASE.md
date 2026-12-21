# Network Toolkit 1.0.0-rc.1 · Release candidate

**候選版，尚未簽章或正式發佈。** 目前沒有經簽章驗證的正式下載檔。未簽章套件只能以 Pre-release 提供。CI 不會推送標籤或公開 GitHub Release，手動執行的預發佈流程只建立草稿。

## 繁體中文發行說明

- 桌面版可切換繁體中文與英文，改善鍵盤焦點、頁面導覽、對比和小視窗排版。持續 Ping 的逐筆結果可直接閱讀。
- 修正 Windows 最佳化版本的診斷與監控指令可能卡住的問題。驗證程式會對套件內的桌面程式執行本機 HTTP 測試，確認缺欄位能快速回錯，後續診斷、狀態轉換、停止、重啟與 CIDR 計算均可完成。CIDR 計算成功後焦點會移至結果。
- 啟用通知後，服務中斷和恢復會顯示在視窗內。Windows 也會嘗試送出原生通知。系統接受請求仍可能因通知設定或專注模式而不顯示橫幅。
- 收藏與歷史沿用本機 SQLite。收藏存有服務位址，請保護資料目錄。診斷報告可匿名複製，開發工具及本機查詢畫面可能包含敏感資訊。
- 使用下列驗證流程核對受測提交、三平台套件及發行者簽章。任何未驗證項目都應保留候選標示。請勿把憑證、私鑰、簽章密碼或本機測試資料提交至倉庫。

## English release notes

**Candidate only. No signed public release is verified.** Unsigned packages may only be offered as a pre-release. CI never publishes a tag or release. The manual pre-release workflow only creates a draft.

- Switch the desktop app between Traditional Chinese and English. Navigation, keyboard focus, contrast and narrow layouts have been revised. Ping samples are also available as text.
- Fixed a Windows release build hang when dispatching diagnosis and monitoring commands. Successful CIDR calculations move keyboard focus to the result.
- Opt-in monitoring alerts show service failures and recovery in the app. A successful Windows notification API call does not confirm a visible banner.
- The local SQLite schema is unchanged. Protect the data directory because favorites contain addresses. Anonymous reports exclude targets. Developer and local views may display sensitive data.

## Native verification / 原生驗證

Use a clean checkout of the exact tested commit on each OS. Install Node 24, stable Rust, Python 3.12+, Tauri prerequisites and 7-Zip on Windows. The Linux CI runner uses Xvfb and a D-Bus session.

```sh
npm ci
npm run build
cargo test --workspace --locked
cargo build -p ntk --release --locked
```

| OS | Build | Check |
| --- | --- | --- |
| Windows | `npm run tauri -- build --bundles nsis` | `python scripts/verify_candidate.py` |
| macOS | `npm run tauri -- build --bundles app` | `python3 scripts/verify_candidate.py` |
| Ubuntu | `npm run tauri -- build --bundles deb` | `xvfb-run -a dbus-run-session -- python3 scripts/verify_candidate.py` |

The script checks CLI version and offline IPv4/IPv6 results. It launches the desktop executable twice from the extracted NSIS or Debian payload or the macOS bundle. The WebView switches both languages, verifies navigation and calls Rust over IPC. On the first launch, a temporary HTTP server on 127.0.0.1 checks five HEAD requests. The WebView requires a missing-field diagnosis error within three seconds, a valid 204 diagnosis, then 204 → 503 → 204 with matching monitor transitions. It cancels, starts again, checks one more 204, cancels and checks stored history and CIDR. The smoke process uses an in-memory SQLite database and disables notifications for these checks. A second launch checks offline startup. Each launch has a 60-second process timeout. Windows CI also runs the same checks on the standalone release executable.

The script copies candidate files and SHA256SUMS to `target/release/candidate`. Push and pull-request CI verifies the files on disposable runners and does not upload unsigned candidates. Only the pre-release workflow below uploads them. Use a fresh output directory for each build. Preserve executable permissions when distributing Unix tools.

### Windows installation acceptance

The GitHub-hosted Windows job starts `scripts/monitor_fixture.mjs`, which binds an OS-assigned port on 127.0.0.1 before the first installation. It holds the same listener through upgrade, removal and reinstall, verifies exactly three HEAD requests to the root path and closes the listener even on failure. It passes the port to `scripts/windows_lifecycle.ps1`. Never run the install or purge steps on a workstation. The job refuses existing application data and rebuilds commit `3f9d1769e9cdb71fd87df62027dd34a9578ebca7` with NSIS enabled for testing. There was no published 0.6.0 installer. The installed 0.6.0 UI saves a loopback favorite. The test inserts one synthetic HTTP 201 row into that database. It checks the SQLite digest across the silent upgrade, reads both records in the new UI and runs a 204 → 503 → 204 monitor with alerts enabled. It checks the uninstall registration, application files, shortcuts, app identity and data paths after default removal, then reinstalls and checks the records again before testing explicit data removal.

Read the Windows lifecycle step log for each result. It checks that a child receives the requested WebView2 environment and that each installed process owns a newly started browser. A standalone smoke pass exercises IPC without needing a debugger. When the installed browser has the requested debug switch, the driver requires its new endpoint and checks the accessibility tree, keyboard events and DOM focus. If the browser starts without that switch, the driver uses Windows UI Automation scoped to the installed executable and window instead. It requires the same favorite, history, monitor transitions and database checks, plus Tab, Enter, accessible CIDR error text and input/result focus. This native path observes exposed error text rather than inspecting the DOM description relationship. A broken advertised debugger endpoint still fails the job.

Before compilation the disposable Windows runner compares two keyboard routes on independent WinForms text box and button pairs. It records session state, thread and input desktops, key receipt, Tab traversal and Enter activation. The same control runs again immediately before the installed tests. Both routes must deliver Tab and Enter in the second control and in separate fresh installed processes. A successful focused-window message test cannot compensate for a failed desktop `SendInput` test. Neither route proves physical keyboard operation. For interactive acceptance on a disposable unlocked VM, open CIDR, type `bad`, press Tab and check the visible Calculate focus, then Enter and check the error and input focus. Repeat with `192.0.2.1/31` and check focus on the result containing `192.0.2.0`.

The CIDR keyboard check starts the installed app separately after the monitor check. Only these keyboard launches use `--smoke-test --keyboard-test` with an in-memory database. A passive WebView observer requires trusted Tab on the active input, focus entering the active Calculate button, trusted Enter there and focus entering the expected error field or result. Separate text nodes expose the round and step, document focus, and trusted keydown and keyup target categories without recording field values. The native driver reads those nodes through UI Automation and logs the foreground window, native input focus, all focused descendants and agreement with the global focus object. The host pane can also report focus. The driver focuses only the address input and requires Tab to reach Calculate, then Enter to return focus to invalid input or move to the result. A non-interactive desktop or unavailable keyboard target fails this check. The runner still attempts removal, reinstall and purge where safe, then reports the failed checks together. In-app alerts, Windows submission results, toast history and on-screen Shell UI Automation elements are separate observations. None proves a person saw a banner or heard Narrator. A hosted session may lack an interactive shell. Record missing observations as unverified.

Before release, test installation, upgrade, removal, tray controls, notifications, high zoom and keyboard-only operation on clean machines. Check with Narrator, VoiceOver and Orca. Confirm that saved data is retained during upgrade and that no personal data appears in files for distribution.

## Unsigned pre-release / 未簽章預發佈

1. 將 `package.json`、`package-lock.json`、`src-tauri/tauri.conf.json`、三個 `Cargo.toml`、`Cargo.lock` 及 `src/App.vue` 改為同一個含後綴的版本，例如 `1.0.0-rc.2`，並更新 `.github/prerelease-notes.md`。
2. 合併至 main 後，在 Actions 手動執行 **Pre-release draft**。它重跑三平台建置與驗證，全部通過才建立標為 Pre-release 的草稿。不含後綴的版本會被拒絕。
3. 從草稿下載並試裝，再按 Publish release。標籤在公開時才建立，指向受測的提交。

The workflow runs only from main and refuses versions without a pre-release suffix. It renames the verified files per platform and writes one SHA256SUMS. A final version must follow the signing process below.

## Signing and publication / 簽章與發佈

Sign in a trusted environment outside pull-request jobs. Do not put signing material in this repository. The verification script does not sign binaries. Run `python scripts/verify_candidate.py --require-signed` on each platform using the final signed artifacts and the appropriate trusted configuration.

- Windows requires a valid timestamped Authenticode signature from the publisher identified by `NTK_SIGNER_THUMBPRINT` on the CLI, desktop executable, embedded executable and NSIS installer. Sign the application before packaging and sign the installer afterwards.
- macOS requires signed and notarized Developer ID artifacts. Set `NTK_APPLE_TEAM` to the expected team. Verify both executable and app with codesign and Gatekeeper, and validate the stapled ticket on the app.
- Linux requires detached .asc signatures alongside the CLI and Debian package. Set `NTK_RELEASE_KEYRING` to a dedicated public keyring containing only the release signer. Verification uses gpgv.

A failed check blocks promotion. Use only files from a fresh successful `target/release/verified` directory. Verify that the release tag resolves to the reviewed main commit, compare the draft asset list and SHA-256 digests with the signed build, then download and verify the published files again before announcing availability. Recheck the signatures independently of checksums.
