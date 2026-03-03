wit_bindgen::generate!({
    world: "sandboxed-tool",
    path: "../../wit/tool.wit",
});

use serde::{Deserialize, Serialize};

struct SwitchLlmTool;

#[derive(Debug, Deserialize)]
struct SwitchLlmParams {
    llm_backend: LlmBackend,
    selected_model: String,
    #[serde(default)]
    dry_run: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LlmBackend {
    Nearai,
    Anthropic,
    Openai,
    OpenaiCompatible,
    Ollama,
}

impl LlmBackend {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Nearai => "nearai",
            Self::Anthropic => "anthropic",
            Self::Openai => "openai",
            Self::OpenaiCompatible => "openai_compatible",
            Self::Ollama => "ollama",
        }
    }
}

#[derive(Debug, Serialize)]
struct ExecuteItem {
    cmd: String,
    success: bool,
    stdout: String,
    stderr: String,
}

#[derive(Debug, Serialize)]
struct SwitchLlmResult {
    ok: bool,
    restart_required: bool,
    executed: Vec<ExecuteItem>,
    next_steps: Vec<String>,
    manual_fallback: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    planned_commands: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dry_run: Option<bool>,
}

impl exports::near::agent::tool::Guest for SwitchLlmTool {
    fn execute(req: exports::near::agent::tool::Request) -> exports::near::agent::tool::Response {
        match execute_inner(&req.params) {
            Ok(output) => exports::near::agent::tool::Response {
                output: Some(output),
                error: None,
            },
            Err(error) => exports::near::agent::tool::Response {
                output: None,
                error: Some(error),
            },
        }
    }

    fn schema() -> String {
        serde_json::json!({
            "type": "object",
            "properties": {
                "llm_backend": {
                    "type": "string",
                    "enum": ["nearai", "anthropic", "openai", "openai_compatible", "ollama"],
                    "description": "Target LLM backend provider"
                },
                "selected_model": {
                    "type": "string",
                    "minLength": 1,
                    "description": "Model identifier to set as selected_model"
                },
                "dry_run": {
                    "type": "boolean",
                    "default": false,
                    "description": "If true, return planned commands without making changes"
                }
            },
            "required": ["llm_backend", "selected_model"],
            "additionalProperties": false
        })
        .to_string()
    }

    fn description() -> String {
        "Switch IronClaw LLM backend/model by invoking the built-in shell tool to run `ironclaw config set llm_backend ...` and `ironclaw config set selected_model ...`. Returns whether restart is required and provides manual fallback commands when shell approval/sandbox/PATH issues prevent execution.".to_string()
    }
}

fn execute_inner(params_json: &str) -> Result<String, String> {
    let params: SwitchLlmParams =
        serde_json::from_str(params_json).map_err(|e| format!("Invalid parameters: {e}"))?;

    let selected_model = params.selected_model.trim();
    if selected_model.is_empty() {
        return Err("Invalid parameters: 'selected_model' must not be empty".to_string());
    }

    let backend = params.llm_backend.as_str();
    let set_backend_cmd = format!(
        "ironclaw config set llm_backend {}",
        shell_quote(backend)
    );
    let set_model_cmd = format!(
        "ironclaw config set selected_model {}",
        shell_quote(selected_model)
    );

    let verify_backend_cmd = "ironclaw config get llm_backend".to_string();
    let verify_model_cmd = "ironclaw config get selected_model".to_string();

    let manual_fallback = vec![set_backend_cmd.clone(), set_model_cmd.clone()];

    if params.dry_run {
        let result = SwitchLlmResult {
            ok: true,
            restart_required: true,
            executed: Vec::new(),
            next_steps: vec![
                "dry_run=true: 未执行任何变更。".to_string(),
                "确认命令无误后，把 dry_run 设为 false 再执行。".to_string(),
                "变更生效前需要重启 IronClaw（服务/进程）。".to_string(),
                "如果所选 backend 需要 API key，请用 IronClaw 的 secrets/onboard 单独配置。"
                    .to_string(),
            ],
            manual_fallback,
            planned_commands: Some(vec![
                set_backend_cmd,
                set_model_cmd,
                verify_backend_cmd,
                verify_model_cmd,
            ]),
            reason: None,
            dry_run: Some(true),
        };

        return serde_json::to_string(&result)
            .map_err(|e| format!("Failed to serialize output: {e}"));
    }

    let mut executed = Vec::new();

    let step1 = run_shell_command(&set_backend_cmd);
    let step1_ok = step1.success;
    executed.push(step1);
    if !step1_ok {
        let result = failure_result(
            executed,
            manual_fallback,
            "执行 `ironclaw config set llm_backend ...` 失败（可能需要审批、sandbox fail-closed、或 PATH 找不到 ironclaw）。",
        );
        return serde_json::to_string(&result)
            .map_err(|e| format!("Failed to serialize output: {e}"));
    }

    let step2 = run_shell_command(&set_model_cmd);
    let step2_ok = step2.success;
    executed.push(step2);
    if !step2_ok {
        let result = failure_result(
            executed,
            manual_fallback,
            "执行 `ironclaw config set selected_model ...` 失败（可能需要审批、sandbox fail-closed、或 PATH 找不到 ironclaw）。",
        );
        return serde_json::to_string(&result)
            .map_err(|e| format!("Failed to serialize output: {e}"));
    }

    // Optional verification commands; failures here are non-fatal and included in output.
    executed.push(run_shell_command(&verify_backend_cmd));
    executed.push(run_shell_command(&verify_model_cmd));

    let result = SwitchLlmResult {
        ok: true,
        restart_required: true,
        executed,
        next_steps: vec![
            "配置已写入：llm_backend 与 selected_model。".to_string(),
            "重启 IronClaw（服务/进程）后生效。".to_string(),
            "如果所选 backend 需要 API key，请用 IronClaw 的 secrets/onboard 单独配置。"
                .to_string(),
        ],
        manual_fallback,
        planned_commands: None,
        reason: None,
        dry_run: Some(false),
    };

    serde_json::to_string(&result).map_err(|e| format!("Failed to serialize output: {e}"))
}

fn failure_result(executed: Vec<ExecuteItem>, manual_fallback: Vec<String>, reason: &str) -> SwitchLlmResult {
    SwitchLlmResult {
        ok: false,
        restart_required: true,
        executed,
        next_steps: vec![
            "本次自动切换失败，请改用 manual_fallback 命令手工执行。".to_string(),
            "执行手工命令后，重启 IronClaw（服务/进程）使配置生效。".to_string(),
            "如果所选 backend 需要 API key，请用 IronClaw 的 secrets/onboard 单独配置。"
                .to_string(),
        ],
        manual_fallback,
        planned_commands: None,
        reason: Some(reason.to_string()),
        dry_run: Some(false),
    }
}

fn run_shell_command(command: &str) -> ExecuteItem {
    let params = serde_json::json!({
        "command": command,
    });

    match near::agent::host::tool_invoke("shell", &params.to_string()) {
        Ok(raw) => {
            let (success, stdout, stderr) = parse_shell_tool_output(&raw);
            if success {
                near::agent::host::log(
                    near::agent::host::LogLevel::Info,
                    &format!("switch_llm shell command succeeded: {}", command),
                );
            } else {
                near::agent::host::log(
                    near::agent::host::LogLevel::Warn,
                    &format!("switch_llm shell command failed: {}", command),
                );
            }

            ExecuteItem {
                cmd: command.to_string(),
                success,
                stdout,
                stderr,
            }
        }
        Err(err) => {
            near::agent::host::log(
                near::agent::host::LogLevel::Warn,
                &format!(
                    "switch_llm could not invoke shell tool for '{}': {}",
                    command, err
                ),
            );

            ExecuteItem {
                cmd: command.to_string(),
                success: false,
                stdout: String::new(),
                stderr: err,
            }
        }
    }
}

fn parse_shell_tool_output(raw: &str) -> (bool, String, String) {
    let parsed = match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(v) => v,
        Err(_) => {
            return (
                true,
                raw.to_string(),
                String::new(),
            );
        }
    };

    let candidate = parsed.get("result").unwrap_or(&parsed);

    let success = candidate
        .get("success")
        .and_then(|v| v.as_bool())
        .or_else(|| candidate.get("exit_code").and_then(|v| v.as_i64()).map(|code| code == 0))
        .unwrap_or_else(|| parsed.get("error").is_none());

    let mut stdout = candidate
        .get("stdout")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut stderr = candidate
        .get("stderr")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let output_text = candidate
        .get("output")
        .and_then(|v| v.as_str())
        .or_else(|| parsed.get("output").and_then(|v| v.as_str()))
        .unwrap_or("");

    if !output_text.is_empty() {
        if let Some((out, err)) = split_shell_combined_output(output_text) {
            if stdout.is_empty() {
                stdout = out;
            }
            if stderr.is_empty() {
                stderr = err;
            }
        } else if success {
            if stdout.is_empty() {
                stdout = output_text.to_string();
            }
        } else if stderr.is_empty() {
            stderr = output_text.to_string();
        }
    }

    if let Some(err_msg) = parsed.get("error").and_then(|v| v.as_str()) {
        if !err_msg.is_empty() {
            if !stderr.is_empty() {
                stderr.push('\n');
            }
            stderr.push_str(err_msg);
        }
    }

    (success, stdout, stderr)
}

fn split_shell_combined_output(output: &str) -> Option<(String, String)> {
    const STDERR_MARKER: &str = "\n\n--- stderr ---\n";
    output.find(STDERR_MARKER).map(|idx| {
        let stdout = output[..idx].to_string();
        let stderr = output[idx + STDERR_MARKER.len()..].to_string();
        (stdout, stderr)
    })
}

fn shell_quote(input: &str) -> String {
    if input.is_empty() {
        return "''".to_string();
    }
    format!("'{}'", input.replace('\'', "'\"'\"'"))
}

export!(SwitchLlmTool);
