//! The Settings commands (`protocol::Command::is_admin`), each one a few of Hermes's own calls
//! from `admin`: the gateway's methods (`model.options`, `cron.manage`, `plugins.manage`,
//! `skills.manage`, `mcp.servers.*`, `toolsets.list`) and `hermes config get/set`. What comes back
//! is shaped by `rows`. Nothing here decides anything Hermes should decide.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{json, Value};

use super::admin::{self, cli, cli_status, cli_stream, Ctx, Gateway, LONG, QUICK};
use super::protocol::{
    AddonKind, Command, ComputerUseDriver, ComputerUseInfo, HermesSettings, ModelChoice,
};
use super::rows;

/// What an admin command needs: Hermes's two doors.
pub struct Admin<'a> {
    pub gateway: &'a Gateway,
    pub ctx: &'a Ctx,
}

fn to_value(value: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

/// Hermes answers `success: false` with its reason in `error`; show that.
fn check_success(result: &Value) -> Result<(), String> {
    if result.get("success").and_then(Value::as_bool) == Some(false)
        || result.get("ok").and_then(Value::as_bool) == Some(false)
    {
        let reason = result
            .get("error")
            .or_else(|| result.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("Hermes said no");
        return Err(reason.to_string());
    }
    Ok(())
}

/// A name that `config set mcp_servers.<name>.enabled` can address.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// The skills Hermes installed from its hub, from the provenance file it keeps
/// (`skills/.hub/lock.json`); none when it can't be read.
fn hub_skills(home: &Path) -> HashSet<String> {
    std::fs::read_to_string(home.join("skills").join(".hub").join("lock.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .map(|lock| rows::hub_names(&lock))
        .unwrap_or_default()
}

impl Admin<'_> {
    async fn rpc(&self, method: &str, params: Value) -> Result<Value, String> {
        self.gateway.call(self.ctx, method, params, QUICK).await
    }

    /// `hermes config get <key> --json`; none when it is not set.
    async fn config_json(&self, key: &str) -> Option<String> {
        cli(self.ctx, &["config", "get", key, "--json"]).await.ok()
    }

    /// Hermes's default model (`model.provider`, `model.default`), the one Settings shows when
    /// the gateway names none. None unless both are set.
    pub async fn configured_model(&self) -> Option<ModelChoice> {
        let config = rows::parse_json(&self.config_json("model").await?)?;
        let choice = rows::model_choice(&Value::Null, Some(&config));
        (!choice.provider.is_empty() && !choice.model.is_empty()).then_some(choice)
    }

    async fn config_list(&self, key: &str) -> Vec<String> {
        self.config_json(key)
            .await
            .map(|out| rows::string_list(&out))
            .unwrap_or_default()
    }

    /// `hermes config set <key> <value>`; `force` for keys Hermes reads but does not list.
    async fn config_set(&self, key: &str, value: &str, force: bool) -> Result<(), String> {
        let mut args = vec!["config", "set", key, value];
        if force {
            args.push("--force");
        }
        cli(self.ctx, &args).await.map(drop)
    }

    async fn config_set_list(&self, key: &str, list: &[String]) -> Result<(), String> {
        self.config_set(key, &to_value(&list)?.to_string(), true)
            .await
    }

    /// Runs one command and gives its data.
    pub async fn run(&self, command: &Command) -> Result<Value, String> {
        // Changes go one at a time; reads don't wait.
        let _write = if command.changes_settings() {
            Some(self.gateway.write_lock().await)
        } else {
            None
        };
        self.run_now(command).await
    }

    async fn run_now(&self, command: &Command) -> Result<Value, String> {
        match command {
            Command::HermesSettings => self.settings(false).await,
            Command::ModelsRefresh => self.settings(true).await,
            Command::ModelSet { provider, model } => {
                self.config_set("model.provider", provider, false).await?;
                self.config_set("model.default", model, false).await?;
                Ok(Value::Null)
            }
            Command::SignIn { provider } => {
                admin::sign_in(self.ctx, provider)?;
                Ok(Value::Null)
            }
            Command::MemorySet { on } => {
                let value = if *on { "true" } else { "false" };
                self.config_set("memory.memory_enabled", value, false)
                    .await?;
                self.config_set("memory.user_profile_enabled", value, false)
                    .await?;
                Ok(Value::Null)
            }
            Command::ApprovalsSet { mode } => {
                self.config_set("approvals.mode", mode.config_value(), false)
                    .await?;
                Ok(Value::Null)
            }
            Command::ThinkingDefaultSet { level } => {
                if !rows::THINKING_LEVELS.contains(&level.as_str()) {
                    return Err(format!("{level} is not a thinking level"));
                }
                // Hermes reads the key but does not list it: if it refuses, say --force.
                if self
                    .config_set("agent.reasoning_effort", level, false)
                    .await
                    .is_err()
                {
                    self.config_set("agent.reasoning_effort", level, true)
                        .await?;
                }
                Ok(Value::Null)
            }
            Command::ComputerUse => self.computer_use().await,
            Command::ComputerUseSet { on } => {
                let current = self.computer_use_toolsets().await;
                let list = rows::with_computer_use(&current, *on);
                self.config_set_list("platform_toolsets.acp", &list).await?;
                Ok(Value::Null)
            }
            Command::TasksList => {
                let result = self
                    .rpc(
                        "cron.manage",
                        json!({ "action": "list", "include_disabled": true }),
                    )
                    .await?;
                to_value(&rows::tasks(&result))
            }
            Command::TaskSet { id, action } => {
                let result = self
                    .rpc(
                        "cron.manage",
                        json!({ "action": action.gateway_action(), "name": id }),
                    )
                    .await?;
                check_success(&result)?;
                Ok(Value::Null)
            }
            Command::AddonsList { kind } => self.addons(*kind).await,
            Command::AddonSet {
                kind,
                name,
                enabled,
            } => {
                self.addon_set(*kind, name, *enabled).await?;
                Ok(Value::Null)
            }
            Command::AddonRemove { kind, name } => {
                self.addon_remove(*kind, name).await?;
                Ok(Value::Null)
            }
            Command::AddonBrowse { kind, query, page } => {
                self.browse(
                    *kind,
                    query.as_deref().unwrap_or("").trim(),
                    page.unwrap_or(1),
                )
                .await
            }
            Command::AddonInstall { kind, identifier } => {
                self.install(*kind, identifier.trim()).await?;
                Ok(Value::Null)
            }
            Command::SlashCatalog => {
                let result = self.rpc("commands.catalog", json!({})).await?;
                to_value(&rows::slash_catalog(&result))
            }
            _ => Err("Not a Settings command".into()),
        }
    }

    async fn computer_use_toolsets(&self) -> Vec<String> {
        let out = self.config_json("platform_toolsets").await;
        rows::acp_toolsets(out.as_deref().unwrap_or(""))
    }

    async fn computer_use_driver(&self) -> Result<ComputerUseDriver, String> {
        let (success, text) = cli_status(self.ctx, &["computer-use", "status"]).await?;
        Ok(rows::computer_use_driver(&text, success))
    }

    async fn computer_use(&self) -> Result<Value, String> {
        let (toolsets, driver) =
            tokio::join!(self.computer_use_toolsets(), self.computer_use_driver());
        to_value(&ComputerUseInfo {
            on: rows::computer_use_enabled(&toolsets),
            driver: driver?,
        })
    }

    /// Hermes installs the driver, each line it prints going to `on_line`; then the new state.
    pub async fn computer_use_install(
        &self,
        on_line: &mut (dyn FnMut(&str) + Send),
    ) -> Result<Value, String> {
        cli_stream(self.ctx, &["computer-use", "install"], on_line).await?;
        self.computer_use().await
    }

    /// The Settings page's state; `refresh` has Hermes fetch each provider's model list again
    /// (it asks the providers, so it gets the long wait).
    async fn settings(&self, refresh: bool) -> Result<Value, String> {
        let (options, memory, approvals, model, thinking) = tokio::join!(
            self.gateway.call(
                self.ctx,
                "model.options",
                json!({ "include_unconfigured": true, "refresh": refresh }),
                if refresh { LONG } else { QUICK },
            ),
            self.config_json("memory.memory_enabled"),
            self.config_json("approvals.mode"),
            self.config_json("model"),
            self.config_json("agent.reasoning_effort"),
        );
        let options = options?;
        let model = model.and_then(|out| rows::parse_json(&out));
        to_value(&HermesSettings {
            model: rows::model_choice(&options, model.as_ref()),
            providers: rows::providers(&options),
            memory: memory.is_none_or(|out| rows::bool_config(&out, true)),
            approvals: rows::approval_mode(&approvals.unwrap_or_default()),
            thinking: rows::thinking_default(&thinking.unwrap_or_default()),
            thread_model: None,
        })
    }

    async fn addons(&self, kind: AddonKind) -> Result<Value, String> {
        let list = match kind {
            AddonKind::Plugins => {
                let result = self
                    .rpc("plugins.manage", json!({ "action": "list" }))
                    .await?;
                rows::plugins(&result)
            }
            AddonKind::Skills => {
                let (list, disabled) = tokio::join!(
                    self.rpc("skills.manage", json!({ "action": "list" })),
                    self.config_list("skills.disabled"),
                );
                rows::skills(&list?, &disabled, &hub_skills(&self.ctx.home))
            }
            AddonKind::Mcp => rows::mcp_servers(&self.rpc("mcp.servers.list", json!({})).await?),
            AddonKind::Toolsets => {
                let (list, disabled) = tokio::join!(
                    self.rpc("toolsets.list", json!({})),
                    self.config_list("agent.disabled_toolsets"),
                );
                rows::toolsets(&list?, &disabled)
            }
        };
        to_value(&list)
    }

    async fn addon_set(&self, kind: AddonKind, name: &str, enabled: bool) -> Result<(), String> {
        match kind {
            AddonKind::Plugins => {
                let result = self
                    .rpc(
                        "plugins.manage",
                        json!({ "action": "toggle", "key": name, "enable": enabled }),
                    )
                    .await?;
                check_success(&result)
            }
            AddonKind::Skills => {
                let list = self.config_list("skills.disabled").await;
                self.config_set_list("skills.disabled", &rows::edit_list(&list, name, !enabled))
                    .await
            }
            AddonKind::Mcp => {
                if !plain_name(name) {
                    return Err("That server's name can't be changed here".into());
                }
                let key = format!("mcp_servers.{name}.enabled");
                self.config_set(&key, if enabled { "true" } else { "false" }, true)
                    .await
            }
            AddonKind::Toolsets => {
                let list = self.config_list("agent.disabled_toolsets").await;
                self.config_set_list(
                    "agent.disabled_toolsets",
                    &rows::edit_list(&list, name, !enabled),
                )
                .await
            }
        }
    }

    async fn addon_remove(&self, kind: AddonKind, name: &str) -> Result<(), String> {
        match kind {
            AddonKind::Plugins => {
                // Hermes removes by the plugin's name; the row's id is its key.
                let listed = self
                    .rpc("plugins.manage", json!({ "action": "list" }))
                    .await?;
                let plugin = rows::plugin_name(&listed, name).unwrap_or_else(|| name.to_string());
                let result = self
                    .rpc(
                        "plugins.manage",
                        json!({ "action": "remove", "name": plugin }),
                    )
                    .await?;
                check_success(&result)
            }
            AddonKind::Skills => {
                if !plain_name(name) {
                    return Err("That skill's name can't be removed here".into());
                }
                cli(self.ctx, &["skills", "uninstall", name, "--yes"])
                    .await
                    .map(drop)
            }
            AddonKind::Mcp => {
                let result = self
                    .rpc("mcp.servers.remove", json!({ "name": name }))
                    .await?;
                check_success(&result)
            }
            AddonKind::Toolsets => Err("Toolsets come with Hermes and can't be removed".into()),
        }
    }

    async fn browse(&self, kind: AddonKind, query: &str, page: u32) -> Result<Value, String> {
        match kind {
            AddonKind::Skills => {
                let installed = self.installed_skills().await;
                if query.is_empty() {
                    let result = self
                        .rpc(
                            "skills.manage",
                            json!({ "action": "browse", "page": page.max(1), "page_size": rows::PAGE_SIZE }),
                        )
                        .await?;
                    return to_value(&rows::skills_page(&result, &installed));
                }
                // The gateway's own search is broken in the Hermes this was built against, so the
                // command line does the searching.
                let found = cli(self.ctx, &["skills", "search", query, "--json"]).await?;
                let list = match rows::parse_json(&found) {
                    Some(Value::Array(items)) => items,
                    _ => Vec::new(),
                };
                to_value(&rows::paginate(rows::skill_hits(&list, &installed), page))
            }
            AddonKind::Mcp => {
                let catalog = self.rpc("mcp.catalog", json!({})).await?;
                to_value(&rows::mcp_page(&catalog, query, page))
            }
            AddonKind::Plugins | AddonKind::Toolsets => {
                Err("There is nothing to browse here".into())
            }
        }
    }

    /// The names of every skill Hermes has, enabled or not, and the hub's.
    async fn installed_skills(&self) -> HashSet<String> {
        let mut names = hub_skills(&self.ctx.home);
        let (list, disabled) = tokio::join!(
            self.rpc("skills.manage", json!({ "action": "list" })),
            self.config_list("skills.disabled"),
        );
        if let Ok(list) = list {
            names.extend(
                rows::skills(&list, &disabled, &HashSet::new())
                    .into_iter()
                    .map(|s| s.name),
            );
        }
        names
    }

    async fn install(&self, kind: AddonKind, identifier: &str) -> Result<(), String> {
        if identifier.is_empty() {
            return Err("Say what to install".into());
        }
        match kind {
            AddonKind::Plugins => {
                // A name with no slash, colon or dot is a catalog entry; anything else a source.
                let source = identifier.contains(['/', ':', '.']);
                let params = if source {
                    json!({ "action": "install", "identifier": identifier, "enable": true })
                } else {
                    json!({ "action": "install", "catalog_name": identifier, "enable": true })
                };
                let result = self
                    .gateway
                    .call(self.ctx, "plugins.manage", params, LONG)
                    .await?;
                check_success(&result)
            }
            AddonKind::Skills => {
                let result = self
                    .gateway
                    .call(
                        self.ctx,
                        "skills.manage",
                        json!({ "action": "install", "query": identifier }),
                        LONG,
                    )
                    .await?;
                check_success(&result)
            }
            AddonKind::Mcp => {
                let result = self
                    .rpc(
                        "mcp.servers.add",
                        json!({ "name": identifier, "preset": identifier }),
                    )
                    .await?;
                check_success(&result)
            }
            AddonKind::Toolsets => Err("Toolsets come with Hermes and can't be installed".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only reads, through a real Hermes. Run by hand:
    /// `ODYSSEUS_TEST_HERMES_HOME=<home> cargo test --lib live_admin -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_admin_reads() {
        use super::super::install::find_hermes;
        use super::super::protocol::AddonKind::*;
        let home = std::path::PathBuf::from(
            std::env::var("ODYSSEUS_TEST_HERMES_HOME").expect("ODYSSEUS_TEST_HERMES_HOME"),
        );
        let path = std::env::var_os("PATH");
        let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
        let program = find_hermes(path.as_deref(), local.as_deref()).expect("hermes");
        let ctx = Ctx { program, home };
        let gateway = Gateway::default();
        let admin = Admin {
            gateway: &gateway,
            ctx: &ctx,
        };
        tauri::async_runtime::block_on(async {
            let show = |name: &str, v: &Result<Value, String>| match v {
                Ok(v) => println!(
                    "{name}: {}",
                    v.to_string().chars().take(700).collect::<String>()
                ),
                Err(e) => println!("{name}: ERROR {e}"),
            };
            show("settings", &admin.run(&Command::HermesSettings).await);
            show("tasks", &admin.run(&Command::TasksList).await);
            for kind in [Plugins, Skills, Mcp, Toolsets] {
                show(
                    &format!("{kind:?}"),
                    &admin.run(&Command::AddonsList { kind }).await,
                );
            }
            for (kind, query) in [(Skills, None), (Skills, Some("pdf")), (Mcp, Some("wiki"))] {
                let command = Command::AddonBrowse {
                    kind,
                    query: query.map(String::from),
                    page: None,
                };
                show(
                    &format!("browse {kind:?} {query:?}"),
                    &admin.run(&command).await,
                );
            }
        });
    }

    #[test]
    fn hermes_refusals_carry_their_reason() {
        assert!(check_success(&json!({ "success": true })).is_ok());
        assert!(check_success(&json!({})).is_ok());
        assert_eq!(
            check_success(&json!({ "success": false, "error": "Job not found" })),
            Err("Job not found".into())
        );
        assert_eq!(
            check_success(&json!({ "ok": false })),
            Err("Hermes said no".into())
        );
    }

    #[test]
    fn only_plain_names_reach_the_command_line() {
        assert!(plain_name("deep-wiki_2"));
        for bad in ["", "-x", "a.b", "a b", "a/b"] {
            assert!(!plain_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_hub_lock_file_names_the_installed_skills() {
        let home = tempfile::tempdir().unwrap();
        assert!(hub_skills(home.path()).is_empty());
        let hub = home.path().join("skills").join(".hub");
        std::fs::create_dir_all(&hub).unwrap();
        std::fs::write(
            hub.join("lock.json"),
            r#"{"version":1,"installed":{"pdf":{}}}"#,
        )
        .unwrap();
        assert!(hub_skills(home.path()).contains("pdf"));
    }
}
