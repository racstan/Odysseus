//! Shaping only: Hermes's gateway and command-line answers into the rows Settings shows
//! (`protocol::AddonInfo` and friends). No input or output happens here, so every function is
//! tested with sample answers. What the answers mean is Hermes's business: nothing is decided
//! here beyond what to display.

use std::collections::HashSet;

use serde_json::Value;

use super::protocol::{
    AddonHit, AddonInfo, AddonPage, ApprovalMode, ComputerUseDriver, ModelChoice, ProviderInfo,
    TaskInfo,
};

/// The toolset that lets Hermes use the computer; `hermes-acp` leaves it out.
pub const COMPUTER_USE: &str = "computer_use";
/// What Hermes uses for the agent link when `platform_toolsets.acp` isn't set.
const ACP_DEFAULT: &str = "hermes-acp";

/// How many rows one page of the skills hub or the MCP catalog shows.
pub const PAGE_SIZE: usize = 20;

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn rows<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// The first line of a description, kept short.
fn first_line(description: &str) -> String {
    let line = description
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if line.chars().count() > 200 {
        line.chars().take(200).collect::<String>() + "…"
    } else {
        line.to_string()
    }
}

/// The JSON in a command's output: all of it, else its last line (a warning may come first).
pub fn parse_json(output: &str) -> Option<Value> {
    let output = output.trim();
    serde_json::from_str(output).ok().or_else(|| {
        let last = output.lines().rev().find(|l| !l.trim().is_empty())?;
        serde_json::from_str(last.trim()).ok()
    })
}

/// A JSON list of strings; anything else (not set, unreadable) is an empty list.
pub fn string_list(output: &str) -> Vec<String> {
    parse_json(output)
        .and_then(|v| match v {
            Value::Array(items) => Some(
                items
                    .into_iter()
                    .filter_map(|i| i.as_str().map(str::to_string))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

/// The toolsets Hermes gives the agent link, from `config get platform_toolsets --json`: its
/// `acp` list, or the default when there is none.
pub fn acp_toolsets(output: &str) -> Vec<String> {
    let list = parse_json(output)
        .as_ref()
        .and_then(|v| v.get("acp"))
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect::<Vec<_>>()
        });
    list.unwrap_or_else(|| vec![ACP_DEFAULT.to_string()])
}

pub fn computer_use_enabled(toolsets: &[String]) -> bool {
    toolsets.iter().any(|t| t == COMPUTER_USE)
}

/// `toolsets` with `computer_use` added or removed; every other entry stays as it was.
pub fn with_computer_use(toolsets: &[String], on: bool) -> Vec<String> {
    let mut list: Vec<String> = toolsets
        .iter()
        .filter(|t| t.as_str() != COMPUTER_USE)
        .cloned()
        .collect();
    if on {
        list.push(COMPUTER_USE.to_string());
    }
    list
}

/// What `hermes computer-use status` printed (`success`: it exited 0) as the driver's state.
pub fn computer_use_driver(output: &str, success: bool) -> ComputerUseDriver {
    let line = output
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("cua-driver:"))
        .or_else(|| output.lines().map(str::trim).find(|l| !l.is_empty()));
    let Some(line) = line else {
        return ComputerUseDriver {
            problem: (!success).then(|| "Hermes didn't report the driver's state".into()),
            ..ComputerUseDriver::default()
        };
    };
    let lower = line.to_lowercase();
    let problem = |text: &str| ComputerUseDriver {
        installed: false,
        version: None,
        problem: Some(text.to_string()),
    };
    if output.to_lowercase().contains("repair required") {
        let repair = output
            .lines()
            .map(str::trim)
            .find(|l| l.to_lowercase().contains("repair required"))
            .unwrap_or(line);
        return problem(&first_line(repair));
    }
    if lower.contains("not installed") {
        return ComputerUseDriver::default();
    }
    if success && lower.contains("installed") {
        let version = line.rfind('(').and_then(|open| {
            let rest = &line[open + 1..];
            rest.find(')')
                .map(|close| rest[..close].trim().to_string())
                .filter(|v| !v.is_empty())
        });
        return ComputerUseDriver {
            installed: true,
            version,
            problem: None,
        };
    }
    problem(&first_line(line))
}

/// `config get <key> --json` as a bool, `default` when it is not set.
pub fn bool_config(output: &str, default: bool) -> bool {
    parse_json(output)
        .and_then(|v| v.as_bool())
        .unwrap_or(default)
}

/// `config get approvals.mode --json`.
pub fn approval_mode(output: &str) -> ApprovalMode {
    match parse_json(output).as_ref().and_then(Value::as_str) {
        Some("smart") => ApprovalMode::Smart,
        Some("off") => ApprovalMode::Off,
        _ => ApprovalMode::Manual,
    }
}

/// The thinking levels Hermes knows (`hermes_constants.VALID_REASONING_EFFORTS`, and "none"): a
/// copy only for when Hermes can't say. Settings shows the levels the current thread offers
/// (`thinkingLevels`); with no thread up, Hermes lists them nowhere Odysseus can read.
pub const THINKING_LEVELS: [&str; 8] = [
    "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra",
];

/// `config get agent.reasoning_effort --json`: the level, "none" when YAML turned it into
/// `false`, and Hermes's own default "medium" when it is empty, unset or not a known level.
pub fn thinking_default(output: &str) -> String {
    match parse_json(output) {
        Some(Value::Bool(false)) => "none".to_string(),
        Some(Value::String(level)) => {
            let level = level.trim().to_lowercase();
            if THINKING_LEVELS.contains(&level.as_str()) {
                level
            } else {
                "medium".to_string()
            }
        }
        _ => "medium".to_string(),
    }
}

/// The default model, from the gateway's `model.options` (its `model` and `provider`), else from
/// `config get model --json` (`{default, provider}`, or a bare model name).
pub fn model_choice(options: &Value, config: Option<&Value>) -> ModelChoice {
    let provider = text(options, "provider");
    let model = text(options, "model");
    if !provider.is_empty() || !model.is_empty() {
        return ModelChoice { provider, model };
    }
    match config {
        Some(Value::String(model)) => ModelChoice {
            provider: String::new(),
            model: model.clone(),
        },
        Some(config) => ModelChoice {
            provider: text(config, "provider"),
            model: text(config, "default"),
        },
        None => ModelChoice::default(),
    }
}

/// `model.options` providers: the ones with credentials first, in Hermes's order.
pub fn providers(options: &Value) -> Vec<ProviderInfo> {
    let mut list: Vec<ProviderInfo> = rows(options, "providers")
        .iter()
        .filter_map(|p| {
            let slug = text(p, "slug");
            if slug.is_empty() {
                return None;
            }
            let name = text(p, "name");
            Some(ProviderInfo {
                name: if name.is_empty() { slug.clone() } else { name },
                slug,
                authenticated: flag(p, "authenticated"),
                current: flag(p, "is_current"),
                models: rows(p, "models")
                    .iter()
                    .filter_map(|m| m.as_str().map(str::to_string))
                    .collect(),
            })
        })
        .collect();
    list.sort_by_key(|p| !p.authenticated);
    list
}

/// `cron.manage` list: one row per scheduled task.
pub fn tasks(result: &Value) -> Vec<TaskInfo> {
    rows(result, "jobs")
        .iter()
        .filter_map(|job| {
            let id = [text(job, "job_id"), text(job, "id")]
                .into_iter()
                .find(|s| !s.is_empty())?;
            let name = text(job, "name");
            let next = text(job, "next_run_at");
            Some(TaskInfo {
                name: if name.is_empty() { id.clone() } else { name },
                id,
                schedule: text(job, "schedule"),
                paused: job.get("enabled").and_then(Value::as_bool) == Some(false)
                    || text(job, "state") == "paused",
                next_run: (!next.is_empty()).then_some(next),
            })
        })
        .collect()
}

/// `plugins.manage` list. A plugin is removed only when the user installed it.
pub fn plugins(result: &Value) -> Vec<AddonInfo> {
    let mut list: Vec<AddonInfo> = rows(result, "plugins")
        .iter()
        .filter_map(|p| {
            let name = text(p, "name");
            let key = text(p, "key");
            if name.is_empty() && key.is_empty() {
                return None;
            }
            let source = text(p, "source");
            Some(AddonInfo {
                id: if key.is_empty() { name.clone() } else { key },
                description: first_line(&text(p, "description")),
                enabled: text(p, "status") == "enabled",
                removable: source == "user",
                source,
                name,
            })
        })
        .collect();
    list.sort_by_key(|p| !p.removable);
    list
}

/// The `name` Hermes wants to remove the plugin with this `id` (its key).
pub fn plugin_name(result: &Value, id: &str) -> Option<String> {
    rows(result, "plugins")
        .iter()
        .find(|p| text(p, "key") == id || text(p, "name") == id)
        .map(|p| text(p, "name"))
}

/// The names of the skills installed from the hub: the keys of `skills/.hub/lock.json`'s
/// `installed` map.
pub fn hub_names(lock: &Value) -> HashSet<String> {
    lock.get("installed")
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
}

/// `skills.manage` list (`{skills: {category: [names]}}`, enabled skills only) and the names in
/// `skills.disabled`. Hub-installed skills can be removed; the others come with Hermes.
pub fn skills(list: &Value, disabled: &[String], hub: &HashSet<String>) -> Vec<AddonInfo> {
    let mut out: Vec<AddonInfo> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let row = |name: &str, category: &str, enabled: bool| AddonInfo {
        id: name.to_string(),
        name: name.to_string(),
        description: category.to_string(),
        enabled,
        removable: hub.contains(name),
        source: if hub.contains(name) {
            "hub"
        } else {
            "built in"
        }
        .to_string(),
    };
    if let Some(categories) = list.get("skills").and_then(Value::as_object) {
        for (category, names) in categories {
            for name in names.as_array().into_iter().flatten() {
                if let Some(name) = name.as_str() {
                    if seen.insert(name.to_string()) {
                        out.push(row(name, category, !disabled.iter().any(|d| d == name)));
                    }
                }
            }
        }
    }
    for name in disabled {
        if seen.insert(name.clone()) {
            out.push(row(name, "", false));
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// `mcp.servers.list`. A server added from a plugin goes with the plugin, so it can't be removed.
pub fn mcp_servers(list: &Value) -> Vec<AddonInfo> {
    rows(list, "servers")
        .iter()
        .filter_map(|s| {
            let name = text(s, "name");
            if name.is_empty() {
                return None;
            }
            let from = [text(s, "description"), text(s, "url"), text(s, "command")]
                .into_iter()
                .find(|d| !d.is_empty())
                .unwrap_or_default();
            let source = text(s, "source");
            Some(AddonInfo {
                id: name.clone(),
                description: first_line(&from),
                enabled: s.get("enabled").and_then(Value::as_bool).unwrap_or(true),
                removable: source != "plugin",
                source: if source.is_empty() {
                    "config".into()
                } else {
                    source
                },
                name,
            })
        })
        .collect()
}

/// `toolsets.list` without the composite sets (`hermes-*`) and the empty ones, against
/// `agent.disabled_toolsets`.
pub fn toolsets(list: &Value, disabled: &[String]) -> Vec<AddonInfo> {
    rows(list, "toolsets")
        .iter()
        .filter_map(|t| {
            let name = text(t, "name");
            let count = t.get("tool_count").and_then(Value::as_u64).unwrap_or(0);
            if name.is_empty() || name.starts_with("hermes-") || count == 0 {
                return None;
            }
            Some(AddonInfo {
                id: name.clone(),
                description: first_line(&text(t, "description")),
                enabled: !disabled.iter().any(|d| d == &name),
                removable: false,
                source: "built in".into(),
                name,
            })
        })
        .collect()
}

/// `list` with `name` in it (`present`) or out of it, sorted, for `skills.disabled` and
/// `agent.disabled_toolsets`.
pub fn edit_list(list: &[String], name: &str, present: bool) -> Vec<String> {
    let mut next: Vec<String> = list.iter().filter(|n| *n != name).cloned().collect();
    if present {
        next.push(name.to_string());
    }
    next.sort();
    next.dedup();
    next
}

/// A skills-hub row, from `skills.manage` browse (`items`) or `skills search --json` (a list):
/// both carry `name`, `description` and `identifier`.
pub fn skill_hits(rows_in: &[Value], installed: &HashSet<String>) -> Vec<AddonHit> {
    rows_in
        .iter()
        .filter_map(|r| {
            let name = text(r, "name");
            let identifier = [text(r, "identifier"), name.clone()]
                .into_iter()
                .find(|s| !s.is_empty())?;
            Some(AddonHit {
                installed: installed.contains(&name),
                description: first_line(&text(r, "description")),
                name,
                identifier,
            })
        })
        .collect()
}

/// A browse answer (`items`, `page`, `total_pages`) as a page.
pub fn skills_page(result: &Value, installed: &HashSet<String>) -> AddonPage {
    AddonPage {
        items: skill_hits(rows(result, "items"), installed),
        page: result.get("page").and_then(Value::as_u64).unwrap_or(1) as u32,
        total_pages: result
            .get("total_pages")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .max(1) as u32,
    }
}

/// `mcp.catalog` entries matching `query` (every word, in the name or description), one page.
pub fn mcp_page(catalog: &Value, query: &str, page: u32) -> AddonPage {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let hits: Vec<AddonHit> = rows(catalog, "servers")
        .iter()
        .filter_map(|s| {
            let name = text(s, "name");
            if name.is_empty() {
                return None;
            }
            let description = first_line(&text(s, "description"));
            let haystack = format!("{name} {description}").to_lowercase();
            words
                .iter()
                .all(|w| haystack.contains(w))
                .then(|| AddonHit {
                    installed: flag(s, "installed"),
                    identifier: name.clone(),
                    name,
                    description,
                })
        })
        .collect();
    paginate(hits, page)
}

/// One page (1-based) of `hits`.
pub fn paginate(hits: Vec<AddonHit>, page: u32) -> AddonPage {
    let total_pages = hits.len().div_ceil(PAGE_SIZE).max(1) as u32;
    let page = page.clamp(1, total_pages);
    let items = hits
        .into_iter()
        .skip((page as usize - 1) * PAGE_SIZE)
        .take(PAGE_SIZE)
        .collect();
    AddonPage {
        items,
        page,
        total_pages,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_is_found_after_a_warning() {
        let out = "warning: something\n[\"a\", \"b\"]\n";
        assert_eq!(string_list(out), vec!["a", "b"]);
        assert!(string_list("Config key not set: x").is_empty());
        assert!(bool_config("true", false));
        assert!(bool_config("nonsense", true));
    }

    #[test]
    fn approvals_default_to_manual() {
        assert_eq!(approval_mode("\"smart\""), ApprovalMode::Smart);
        assert_eq!(approval_mode("\"off\"\n"), ApprovalMode::Off);
        assert_eq!(approval_mode("\"manual\""), ApprovalMode::Manual);
        assert_eq!(approval_mode("Config key not set"), ApprovalMode::Manual);
    }

    #[test]
    fn thinking_default_falls_back_to_medium() {
        assert_eq!(thinking_default("\"high\""), "high");
        assert_eq!(thinking_default("\"XHigh\"\n"), "xhigh");
        assert_eq!(thinking_default("false"), "none");
        assert_eq!(thinking_default("\"\""), "medium");
        assert_eq!(thinking_default("\"hgih\""), "medium");
        assert_eq!(thinking_default("Config key not set"), "medium");
    }

    #[test]
    fn providers_list_the_signed_in_ones_first() {
        let options = json!({
            "model": "m1", "provider": "b",
            "providers": [
                { "slug": "a", "name": "Alpha", "authenticated": false, "is_current": false, "models": [] },
                { "slug": "b", "name": "Beta", "authenticated": true, "is_current": true, "models": ["m1", "m2"] },
                { "name": "no slug" }
            ]
        });
        let list = providers(&options);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].slug, "b");
        assert!(list[0].current && list[0].authenticated);
        assert_eq!(list[0].models, vec!["m1", "m2"]);
        assert_eq!(list[1].name, "Alpha");
        let choice = model_choice(&options, None);
        assert_eq!(
            (choice.provider.as_str(), choice.model.as_str()),
            ("b", "m1")
        );
        let from_config = model_choice(&json!({}), Some(&json!({"default": "x", "provider": "p"})));
        assert_eq!(
            (from_config.provider.as_str(), from_config.model.as_str()),
            ("p", "x")
        );
        assert_eq!(model_choice(&json!({}), Some(&json!("bare"))).model, "bare");
    }

    #[test]
    fn tasks_read_hermes_job_rows() {
        let result = json!({ "success": true, "count": 2, "jobs": [
            { "job_id": "abc", "name": "Water the plants", "schedule": "every 1d",
              "enabled": true, "state": "scheduled", "next_run_at": "2026-12-10T08:00:00+00:00" },
            { "job_id": "def", "name": "", "schedule": "0 9 * * 1", "enabled": false,
              "state": "paused", "next_run_at": null }
        ]});
        let list = tasks(&result);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Water the plants");
        assert!(!list[0].paused);
        assert_eq!(
            list[0].next_run.as_deref(),
            Some("2026-12-10T08:00:00+00:00")
        );
        assert!(list[1].paused);
        assert_eq!(list[1].name, "def");
        assert_eq!(list[1].next_run, None);
    }

    #[test]
    fn plugins_show_user_installs_first_and_only_those_are_removable() {
        let result = json!({ "plugins": [
            { "name": "a2a-platform", "key": "platforms/a2a", "description": "First line\nsecond",
              "source": "bundled", "status": "not enabled" },
            { "name": "mine", "key": "mine", "description": "", "source": "user", "status": "enabled" },
            { "name": "off", "key": "off", "source": "user", "status": "disabled" }
        ]});
        let list = plugins(&result);
        assert_eq!(list[0].name, "mine");
        assert!(list[0].removable && list[0].enabled);
        assert!(!list[1].enabled && list[1].removable);
        assert_eq!(list[2].id, "platforms/a2a");
        assert_eq!(list[2].description, "First line");
        assert!(!list[2].removable && !list[2].enabled);
        assert_eq!(
            plugin_name(&result, "platforms/a2a").as_deref(),
            Some("a2a-platform")
        );
        assert_eq!(plugin_name(&result, "missing"), None);
    }

    #[test]
    fn skills_combine_enabled_and_disabled_ones() {
        let list =
            json!({ "skills": { "web": ["blocked-page-recovery"], "research": ["arxiv", "Pdf"] } });
        let hub: HashSet<String> = ["arxiv".to_string()].into();
        let rows = skills(&list, &["pdf".to_string(), "Pdf".to_string()], &hub);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["arxiv", "blocked-page-recovery", "Pdf", "pdf"]);
        assert!(rows[0].enabled && rows[0].removable && rows[0].source == "hub");
        assert!(!rows[2].enabled && rows[2].description == "research");
        assert!(!rows[3].enabled && rows[3].description.is_empty());
        let lock = json!({ "version": 1, "installed": { "arxiv": {}, "x": {} } });
        assert_eq!(hub_names(&lock).len(), 2);
        assert!(hub_names(&json!({})).is_empty());
    }

    #[test]
    fn toolsets_leave_out_composites_and_empty_sets() {
        let list = json!({ "toolsets": [
            { "name": "browser", "description": "Browse", "tool_count": 4, "enabled": true },
            { "name": "hermes-acp", "description": "Composite", "tool_count": 30, "enabled": true },
            { "name": "bot_room", "description": "Nothing", "tool_count": 0, "enabled": false },
            { "name": "web", "description": "Search", "tool_count": 2, "enabled": true }
        ]});
        let rows = toolsets(&list, &["web".to_string()]);
        let names: Vec<(&str, bool)> = rows.iter().map(|r| (r.name.as_str(), r.enabled)).collect();
        assert_eq!(names, vec![("browser", true), ("web", false)]);
        assert!(rows.iter().all(|r| !r.removable));
    }

    #[test]
    fn disabled_lists_are_edited_sorted_without_repeats() {
        let list = vec!["b".to_string(), "a".to_string()];
        assert_eq!(edit_list(&list, "c", true), vec!["a", "b", "c"]);
        assert_eq!(edit_list(&list, "a", true), vec!["a", "b"]);
        assert_eq!(edit_list(&list, "a", false), vec!["b"]);
        assert_eq!(edit_list(&[], "a", false), Vec::<String>::new());
    }

    #[test]
    fn mcp_servers_keep_plugin_servers_unremovable() {
        let list = json!({ "servers": [
            { "name": "deepwiki", "url": "https://mcp.deepwiki.com/mcp", "enabled": false, "source": "config" },
            { "name": "from-plugin", "description": "Added by a plugin", "enabled": true, "source": "plugin" }
        ]});
        let rows = mcp_servers(&list);
        assert_eq!(rows[0].description, "https://mcp.deepwiki.com/mcp");
        assert!(!rows[0].enabled && rows[0].removable);
        assert!(rows[1].enabled && !rows[1].removable);
    }

    #[test]
    fn the_catalog_is_filtered_and_paged_for_display() {
        let servers: Vec<Value> = (0..45)
            .map(|i| json!({ "name": format!("srv{i}"), "description": if i == 7 { "Maps and routes" } else { "Other" }, "installed": i == 1 }))
            .collect();
        let catalog = json!({ "servers": servers });
        let all = mcp_page(&catalog, "", 1);
        assert_eq!((all.items.len(), all.total_pages), (20, 3));
        assert!(all.items[1].installed);
        assert_eq!(mcp_page(&catalog, "", 3).items.len(), 5);
        assert_eq!(mcp_page(&catalog, "", 99).page, 3);
        let found = mcp_page(&catalog, "MAPS routes", 1);
        assert_eq!(found.items.len(), 1);
        assert_eq!(found.items[0].identifier, "srv7");
        assert_eq!(mcp_page(&json!({}), "", 1).total_pages, 1);
    }

    #[test]
    fn hub_rows_carry_their_identifier() {
        let browse = json!({ "items": [
            { "name": "pdf", "description": "Read PDFs", "identifier": "official/docs/pdf" },
            { "name": "bare", "description": "" }
        ], "page": 2, "total_pages": 9 });
        let installed: HashSet<String> = ["bare".to_string()].into();
        let page = skills_page(&browse, &installed);
        assert_eq!((page.page, page.total_pages), (2, 9));
        assert_eq!(page.items[0].identifier, "official/docs/pdf");
        assert!(!page.items[0].installed && page.items[1].installed);
        assert_eq!(page.items[1].identifier, "bare");
        let none = skills_page(&json!({}), &installed);
        assert_eq!((none.items.len(), none.page, none.total_pages), (0, 1, 1));
    }

    #[test]
    fn the_acp_toolsets_default_and_edit() {
        let default = acp_toolsets("{}");
        assert_eq!(default, ["hermes-acp"]);
        assert!(!computer_use_enabled(&default));
        assert_eq!(acp_toolsets("not json"), ["hermes-acp"]);
        let set = acp_toolsets(r#"{"cli": ["x"], "acp": ["hermes-acp", "web"]}"#);
        assert_eq!(set, ["hermes-acp", "web"]);
        let on = with_computer_use(&set, true);
        assert_eq!(on, ["hermes-acp", "web", "computer_use"]);
        assert!(computer_use_enabled(&on));
        // Turning on twice adds it once; off keeps the rest.
        assert_eq!(with_computer_use(&on, true), on);
        assert_eq!(with_computer_use(&on, false), set);
        assert_eq!(
            with_computer_use(&default, true),
            ["hermes-acp", "computer_use"]
        );
    }

    #[test]
    fn the_driver_status_is_read_from_hermes_text() {
        let ok = computer_use_driver(
            "cua-driver: installed at C:\\x\\cua-driver.exe (0.52.0)\n",
            true,
        );
        assert!(ok.installed);
        assert_eq!(ok.version.as_deref(), Some("0.52.0"));
        assert_eq!(ok.problem, None);

        let missing = computer_use_driver("cua-driver: not installed\n", false);
        assert_eq!(missing, ComputerUseDriver::default());

        let broken = computer_use_driver(
            "cua-driver: installed at C:\\x (0.1)\nRepair required: the daemon is stale\n",
            false,
        );
        assert!(!broken.installed);
        assert_eq!(
            broken.problem.as_deref(),
            Some("Repair required: the daemon is stale")
        );

        let odd = computer_use_driver("Traceback boom\n", false);
        assert!(!odd.installed);
        assert_eq!(odd.problem.as_deref(), Some("Traceback boom"));
        assert!(computer_use_driver("", false).problem.is_some());
        assert_eq!(computer_use_driver("", true), ComputerUseDriver::default());
    }
}
