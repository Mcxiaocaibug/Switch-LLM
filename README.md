# switch-llm (WASM Tool for IronClaw)

`switch_llm` 是一个 IronClaw WASM Tool 扩展，用于在聊天面板里一键切换：

- `llm_backend`
- `selected_model`

它不会写入 API Key，也不会直接改 `~/.ironclaw/.env` 或数据库。
它通过 `tool_invoke("shell", ...)` 调用内置 shell 执行：

- `ironclaw config set llm_backend ...`
- `ironclaw config set selected_model ...`

并明确返回 `restart_required: true`。

## 文件结构

```text
tools-src/switch-llm/
├── Cargo.toml
├── build.sh
├── README.md
├── src/
│   └── lib.rs
└── switch-llm.capabilities.json
```

## 构建

前置依赖：

- Rust target: `wasm32-wasip2`
- `wasm-tools`

```bash
rustup target add wasm32-wasip2
cargo install wasm-tools

cd tools-src/switch-llm
chmod +x build.sh
./build.sh
```

构建产物：

- `switch-llm.wasm`（组件格式）
- `switch-llm.capabilities.json`
- `switch-llm.tar.gz`（便于面板 URL 安装）

## 在面板安装（Install WASM Extension）

在 IronClaw Web 面板选择 **Install WASM Extension**，粘贴 `tar.gz` 直链，例如：

- `https://github.com/<your-org>/<your-repo>/releases/download/v0.1.0/switch-llm.tar.gz`

## 聊天调用示例

### 1) dry-run

```json
{
  "llm_backend": "openai",
  "selected_model": "gpt-4.1-mini",
  "dry_run": true
}
```

### 2) 真正执行

```json
{
  "llm_backend": "anthropic",
  "selected_model": "claude-3-7-sonnet",
  "dry_run": false
}
```

## 示例输出 JSON

### dry_run=true

```json
{
  "ok": true,
  "restart_required": true,
  "executed": [],
  "manual_fallback": [
    "ironclaw config set llm_backend 'openai'",
    "ironclaw config set selected_model 'gpt-4.1-mini'"
  ],
  "planned_commands": [
    "ironclaw config set llm_backend 'openai'",
    "ironclaw config set selected_model 'gpt-4.1-mini'",
    "ironclaw config get llm_backend",
    "ironclaw config get selected_model"
  ],
  "next_steps": [
    "dry_run=true: 未执行任何变更。",
    "确认命令无误后，把 dry_run 设为 false 再执行。",
    "变更生效前需要重启 IronClaw（服务/进程）。",
    "如果所选 backend 需要 API key，请用 IronClaw 的 secrets/onboard 单独配置。"
  ]
}
```

### dry_run=false（成功）

```json
{
  "ok": true,
  "restart_required": true,
  "executed": [
    {
      "cmd": "ironclaw config set llm_backend 'anthropic'",
      "success": true,
      "stdout": "",
      "stderr": ""
    },
    {
      "cmd": "ironclaw config set selected_model 'claude-3-7-sonnet'",
      "success": true,
      "stdout": "",
      "stderr": ""
    },
    {
      "cmd": "ironclaw config get llm_backend",
      "success": true,
      "stdout": "anthropic",
      "stderr": ""
    },
    {
      "cmd": "ironclaw config get selected_model",
      "success": true,
      "stdout": "claude-3-7-sonnet",
      "stderr": ""
    }
  ],
  "manual_fallback": [
    "ironclaw config set llm_backend 'anthropic'",
    "ironclaw config set selected_model 'claude-3-7-sonnet'"
  ],
  "next_steps": [
    "配置已写入：llm_backend 与 selected_model。",
    "重启 IronClaw（服务/进程）后生效。",
    "如果所选 backend 需要 API key，请用 IronClaw 的 secrets/onboard 单独配置。"
  ]
}
```

### shell 失败（审批/沙箱/PATH）

```json
{
  "ok": false,
  "restart_required": true,
  "reason": "执行 `ironclaw config set llm_backend ...` 失败（可能需要审批、sandbox fail-closed、或 PATH 找不到 ironclaw）。",
  "executed": [
    {
      "cmd": "ironclaw config set llm_backend 'openai'",
      "success": false,
      "stdout": "",
      "stderr": "Tool invocation failed: approval required"
    }
  ],
  "manual_fallback": [
    "ironclaw config set llm_backend 'openai'",
    "ironclaw config set selected_model 'gpt-4.1-mini'"
  ],
  "next_steps": [
    "本次自动切换失败，请改用 manual_fallback 命令手工执行。",
    "执行手工命令后，重启 IronClaw（服务/进程）使配置生效。",
    "如果所选 backend 需要 API key，请用 IronClaw 的 secrets/onboard 单独配置。"
  ]
}
```

## 常见失败排查

1. shell 需要人工审批

- 现象：`tool_invoke("shell", ...)` 返回审批相关错误。
- 处理：在 UI 同意 shell 执行，或复制 `manual_fallback` 手工执行。

2. Docker sandbox fail-closed

- 现象：stderr 含 sandbox 初始化失败/容器不可用。
- 处理：修复 Docker/sandbox 后重试；或用 fallback 命令手工执行。

3. PATH 找不到 `ironclaw`

- 现象：stderr 类似 `ironclaw: command not found`。
- 处理：确保 IronClaw CLI 在 shell PATH 中，或用绝对路径替换命令。

4. backend 需要密钥但未配置

- 现象：切换后模型调用认证失败。
- 处理：请用 IronClaw 的 secrets/onboard 单独配置 API key。

## GitHub Release 打包发布（CLI）

```bash
# 1) 构建
cd tools-src/switch-llm
./build.sh

# 2) 打 tag 并推送（示例）
git add .
git commit -m "Add switch-llm WASM extension"
git tag v0.1.0
git push origin main --tags

# 3) 上传产物到 Release（任选其一）
# GitHub CLI:
gh release create v0.1.0 \
  ./switch-llm.tar.gz \
  ./switch-llm.wasm \
  ./switch-llm.capabilities.json \
  --title "switch-llm v0.1.0" \
  --notes "WASM tool to switch llm backend/model via ironclaw config set"
```

发布后，把 `switch-llm.tar.gz` 的下载直链粘贴到面板 **Install WASM Extension** 即可安装。
