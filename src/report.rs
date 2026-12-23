//! Output formats: human-readable text, JSON and SARIF 2.1.0.

use serde_json::{Value, json};

use crate::checks::{Finding, RULES};
use crate::model::Lockfile;

pub const TOOL_NAME: &str = env!("CARGO_PKG_NAME");
pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");
const INFO_URI: &str = "https://github.com/TM-59/lock-file-guard";

pub fn text(lockfiles: &[Lockfile], findings: &[Finding]) -> String {
    let mut out = String::new();
    for f in findings {
        out.push_str(&format!(
            "{}:{}: {}[{}] {}\n",
            f.path,
            f.line,
            f.rule.level.as_str(),
            f.rule.id,
            f.message
        ));
    }
    let packages: usize = lockfiles.iter().map(|l| l.packages.len()).sum();
    out.push_str(&format!(
        "{} finding(s) in {} lockfile(s), {} package(s) checked\n",
        findings.len(),
        lockfiles.len(),
        packages
    ));
    out
}

pub fn json(lockfiles: &[Lockfile], findings: &[Finding]) -> Value {
    json!({
        "tool": TOOL_NAME,
        "version": TOOL_VERSION,
        "lockfiles": lockfiles.iter().map(|l| json!({
            "path": l.path.to_string_lossy().replace('\\', "/"),
            "ecosystem": l.ecosystem,
            "packages": l.packages.len(),
        })).collect::<Vec<_>>(),
        "findings": findings.iter().map(|f| json!({
            "rule": f.rule.id,
            "name": f.rule.name,
            "level": f.rule.level.as_str(),
            "path": f.path,
            "line": f.line,
            "package": f.package,
            "message": f.message,
        })).collect::<Vec<_>>(),
    })
}

pub fn sarif(findings: &[Finding]) -> Value {
    let rules: Vec<Value> = RULES
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "name": r.name,
                "shortDescription": { "text": r.short },
                "fullDescription": { "text": r.help },
                "help": { "text": r.help },
                "defaultConfiguration": { "level": r.level.as_str() },
                "helpUri": format!("{INFO_URI}#rules"),
            })
        })
        .collect();
    let results: Vec<Value> = findings
        .iter()
        .map(|f| {
            let index = RULES.iter().position(|r| r.id == f.rule.id).unwrap_or(0);
            json!({
                "ruleId": f.rule.id,
                "ruleIndex": index,
                "level": f.rule.level.as_str(),
                "message": { "text": f.message },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": f.path.trim_start_matches("./") },
                        "region": { "startLine": f.line },
                    }
                }],
                "partialFingerprints": {
                    "lockFileGuard/v1": format!("{}:{}:{}", f.rule.id, f.path.trim_start_matches("./"), f.package),
                },
            })
        })
        .collect();
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": { "driver": {
                "name": TOOL_NAME,
                "version": TOOL_VERSION,
                "informationUri": INFO_URI,
                "rules": rules,
            }},
            "results": results,
        }],
    })
}
