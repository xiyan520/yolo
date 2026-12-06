//! Class list and per-class enable flags, ported from
//! `PDAI_GUI.ClassFilterManager`.
//!
//! Names come from the ONNX `metadata_props` entry (`names` / `labels` /
//! `class_names` / ...), which YOLO exports as either a JSON array, a JSON
//! object keyed by index, or a Python `dict` literal. When the graph carries no
//! names the original generates them from the model family:
//!
//! * `wa` / `sjz1`: 身体 / 头部 / 队友 / 人机 / 准星, enemy = 0 and 6 (wa) or 0 and 5 (sjz1)
//! * everything else: 目标N / 类别N, only class 0 enabled

use std::collections::BTreeMap;

use ort::session::Session;

use crate::models::ModelKind;


#[derive(Debug, Clone)]
pub struct ClassEntry {
    pub id: i32,
    pub name: String,
    pub enabled: bool,
    pub is_enemy: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ClassFilter {
    pub model: String,
    pub entries: Vec<ClassEntry>,
}

impl ClassFilter {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Enable flag indexed by class id, for the per-frame aiming check.
    pub fn enabled_table(&self) -> Vec<bool> {
        let size = self
            .entries
            .iter()
            .map(|entry| entry.id.max(0) as usize + 1)
            .max()
            .unwrap_or(0);
        let mut table = vec![false; size];
        for entry in &self.entries {
            if entry.id >= 0 {
                table[entry.id as usize] = entry.enabled;
            }
        }
        table
    }

    pub fn enabled_count(&self) -> usize {
        self.entries.iter().filter(|e| e.enabled).count()
    }

    /// Restores the per-class flags saved in `config.json`.
    pub fn apply_states(&mut self, states: &BTreeMap<String, bool>) {
        if states.is_empty() {
            return;
        }
        for entry in &mut self.entries {
            if let Some(value) = states.get(&entry.id.to_string()) {
                entry.enabled = *value;
            }
        }
    }

    pub fn states(&self) -> BTreeMap<String, bool> {
        self.entries
            .iter()
            .map(|entry| (entry.id.to_string(), entry.enabled))
            .collect()
    }

    pub fn toggle(&mut self, id: i32) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.enabled = !entry.enabled;
        }
    }

    pub fn enable_all(&mut self) {
        for entry in &mut self.entries {
            entry.enabled = true;
        }
    }

    pub fn disable_all(&mut self) {
        for entry in &mut self.entries {
            entry.enabled = false;
        }
    }

    /// `ClassFilterManager.ApplyEnemyOnlyPreset`.
    pub fn enemy_only(&mut self) {
        for entry in &mut self.entries {
            entry.enabled = entry.is_enemy;
        }
    }

}

/// Builds the class list for a freshly loaded model.
pub fn build(
    session: &Session,
    model: &str,
    kind: ModelKind,
    num_classes: usize,
) -> ClassFilter {
    // A compact export (`..., 6`) reports no class count at all. Leaving the list
    // empty makes the aiming loop accept every detection instead of silently
    // dropping everything above label 0.
    if num_classes == 0 {
        return ClassFilter {
            model: model.to_string(),
            entries: Vec::new(),
        };
    }

    let count = num_classes;
    let names = class_names(session);

    let mut filter = ClassFilter {
        model: model.to_string(),
        entries: Vec::with_capacity(count),
    };

    let lower = model.to_lowercase();

    // `SJvxCkZPyTwzuoPIkoSoKMyckQkh`: when the graph carries names, use them and
    // keep the family's enable rule — 三角洲 is `id == 0 || id == 5`, every other
    // model turns every class on. Enemy flag stays true for all of them.
    if let Some(names) = names {
        // 三角洲 7 类：0 敌人 / 1 敌人头部 / 2 队友 / 3 小兵 / 4 倒地 / 5 假人 / 6 假人头。
        // 默认只开真敌人（身体 + 头部）：`假人` 同样是合法类别，默认打开会让锁定在
        // 训练假人和真人之间来回跳——这是「乱锁」最常见的来源。要打假人请去类别页。
        let is_delta = lower == "wa" || lower == "sjz1";
        // YOLO26 端到端模型默认只开身体/头部：工具、倒地、队友默认打开会让
        // 锁定在假目标之间来回跳。按模型类型判断，重命名/自训练的同族模型
        // 也走这条规则，而不只是 id == "v26m"。
        let is_v26 = kind == ModelKind::Yolo26 || lower == "v26m";
        let labels: Vec<String> = (0..count)
            .map(|id| names.get(id).cloned().unwrap_or_else(|| format!("目标{id}")))
            .collect();
        let default_on: Vec<bool> = labels
            .iter()
            .map(|name| {
                let name = name.to_lowercase();
                name.contains("body")
                    || name.contains("head")
                    || name.contains("身体")
                    || name.contains("头")
            })
            .collect();
        let any_default = default_on.iter().any(|value| *value);
        for (id, name) in labels.into_iter().enumerate() {
            // 原程序 `IsSdFVCWzTYdCGlRuABjHZoMInPrA`：`wa` = 0/6，`sjz1` = 0/5，
            // 其余模型默认全开；v26 同族按上面的身体/头部白名单收窄。
            let enabled = if is_delta {
                id == 0 || id == 5
            } else if is_v26 {
                // 名字一个都对不上时退回第 0 类，避免“一个都没开”导致完全不锁。
                default_on[id] || (!any_default && id == 0)
            } else {
                true
            };
            filter.entries.push(ClassEntry {
                id: id as i32,
                name,
                enabled,
                is_enemy: true,
            });
        }
        return filter;
    }

    // 三角洲 (wa / sjz1) family.
    if lower == "wa" || lower == "sjz1" {
        let names = ["身体", "头部", "队友", "人机", "准星"];
        let enemy = [true, true, false, true, false];
        let enemy_ids: &[i32] = if lower == "wa" { &[0, 6] } else { &[0, 5] };
        for id in 0..count {
            let name = names
                .get(id)
                .cloned()
                .map(str::to_string)
                .unwrap_or_else(|| format!("目标{id}"));
            filter.entries.push(ClassEntry {
                id: id as i32,
                name,
                enabled: enemy_ids.contains(&(id as i32)),
                is_enemy: enemy.get(id).copied().unwrap_or(true),
            });
        }
        return filter;
    }

    for id in 0..count {
        filter.entries.push(ClassEntry {
            id: id as i32,
            name: format!("目标{id}"),
            enabled: id == 0,
            is_enemy: true,
        });
    }
    filter
}


mod metadata;

pub use metadata::{class_names, is_head_name};
