//! Validates contracts/fixtures against contracts/schema with a real JSON
//! Schema engine (draft 2020-12). The Rust and TS hand-written parsers are
//! tested against the same fixtures; this proves the fixtures match the schema.

use std::{collections::BTreeMap, fs, path::Path};

use jsonschema::{Draft, Registry, Validator};
use serde_json::{Value, json};

use crate::{Done, Failure, repo};

const INTENTS: &str = "https://tahtapilot.local/contracts/v2/intents.schema.json";

struct Contracts {
    envelope: Validator,
    /// The arguments of each intent of state model 2 (ADR 0020).
    args: BTreeMap<String, Validator>,
}

fn load(root: &Path, file: &str) -> Result<Value, Failure> {
    serde_json::from_str(&repo::read(root, file)?).map_err(|e| Failure::new(format!("{file}: {e}")))
}

fn wrong(validator: &Validator, value: &Value) -> Option<String> {
    let errors: Vec<String> = validator
        .iter_errors(value)
        .map(|e| format!("data{} {e}", e.instance_path()))
        .collect();
    (!errors.is_empty()).then(|| errors.join(", "))
}

impl Contracts {
    fn load(root: &Path) -> Result<Self, Failure> {
        let intents = load(root, "contracts/schema/v2/intents.schema.json")?;
        let mut registry = Registry::new().draft(Draft::Draft202012);
        for file in ["state", "intents"] {
            let schema = load(root, &format!("contracts/schema/v2/{file}.schema.json"))?;
            let id = schema["$id"].as_str().unwrap_or_default().to_owned();
            registry = registry.add(id, schema)?;
        }
        let registry = registry.prepare()?;
        let build = |schema: &Value| {
            jsonschema::options()
                .with_draft(Draft::Draft202012)
                .with_registry(&registry)
                .build(schema)
                .map_err(|e| Failure::new(format!("şema: {e}")))
        };
        let envelope = build(&load(root, "contracts/schema/envelope.schema.json")?)?;
        let mut args = BTreeMap::new();
        for kind in intents["properties"]
            .as_object()
            .into_iter()
            .flat_map(|p| p.keys())
        {
            args.insert(
                kind.clone(),
                build(&json!({ "$ref": format!("{INTENTS}#/properties/{kind}") }))?,
            );
        }
        Ok(Self { envelope, args })
    }

    /// What is wrong with a message; state model 2 also looks at an intent's arguments.
    fn check(&self, message: &Value, model2: bool) -> Option<String> {
        let error = wrong(&self.envelope, message);
        if error.is_some() || !model2 || message["kind"] != "intent" {
            return error;
        }
        let kind = message["type"].as_str().unwrap_or_default();
        match self.args.get(kind) {
            None => Some(format!("bilinmeyen niyet {kind}")),
            Some(args) => wrong(args, &message["args"]),
        }
    }
}

pub fn run(root: &Path) -> Done {
    let contracts = Contracts::load(root)?;
    let mut problems = Vec::new();
    for (model, model2) in [("", false), ("v2/", true)] {
        for (dir, valid) in [("valid", true), ("invalid", false)] {
            let folder = format!("contracts/fixtures/{model}{dir}");
            let mut names = fs::read_dir(root.join(&folder))?
                .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
                .collect::<Result<Vec<_>, _>>()?;
            names.retain(|name| name.ends_with(".json"));
            names.sort_unstable();
            if names.is_empty() {
                problems.push(format!("{folder}: örnek yok"));
            }
            for name in names {
                let error = contracts.check(&load(root, &format!("{folder}/{name}"))?, model2);
                if error.is_none() != valid {
                    let error = error.unwrap_or_else(|| "şema bunu kabul etti".into());
                    problems.push(format!("{model}{dir}/{name}: {error}"));
                }
            }
        }
    }
    let report = jsonschema::options()
        .with_draft(Draft::Draft202012)
        .build(&load(root, "contracts/schema/board-report.schema.json")?)
        .map_err(|e| Failure::new(format!("şema: {e}")))?;
    let cases: Vec<Value> =
        serde_json::from_str(&repo::read(root, "contracts/fixtures/board-report.json")?)
            .map_err(|e| Failure::new(format!("board-report.json: {e}")))?;
    for case in cases {
        let valid = case["valid"].as_bool().unwrap_or(false);
        let error = wrong(&report, &case["value"]);
        if error.is_none() != valid {
            let error = error.unwrap_or_else(|| "şema bunu kabul etti".into());
            let name = case["name"].as_str().unwrap_or("?");
            problems.push(format!("board-report/{name}: {error}"));
        }
    }
    let packaged = repo::read(root, "packaging/server-pubkey.txt")?;
    let key = packaged
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or_default();
    let config = repo::read(root, "board/tahtapilotd/src/config.rs")?;
    if !config.contains(&format!("PACKAGED_SERVER_KEY: &str = \"{key}\";")) {
        problems.push(
            "board/tahtapilotd/src/config.rs: PACKAGED_SERVER_KEY differs from packaging/server-pubkey.txt"
                .into(),
        );
    }
    if !problems.is_empty() {
        return Err(Failure::new(problems.join("\n")));
    }
    println!("contracts: fixture'lar şemayla uyumlu");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_intent_is_checked_against_the_arguments_of_its_type() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let contracts = Contracts::load(&root).ok().expect("schemas");
        let mut message = load(
            &root,
            "contracts/fixtures/v2/valid/intent-audio-set-volume.json",
        )
        .ok()
        .expect("fixture");
        assert_eq!(contracts.check(&message, true), None);
        message["args"] = json!({ "volume": "çok" });
        assert_eq!(contracts.check(&message, false), None);
        assert!(contracts.check(&message, true).is_some());
        message["type"] = json!("yok.boyle");
        assert!(contracts.check(&message, true).is_some());
    }
}
