# release-assets

预构建的平台资产（按 tag 分目录），由 `.github/workflows/release.yml` 在打 tag 时自动附加到 GitHub Release。

- `v0.1.0/`：macOS arm64 的 `.dmg` 与 `.app.zip`（在 macOS 上通过 `scripts/bundle_macos.sh` 构建）
