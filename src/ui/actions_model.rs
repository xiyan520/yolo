use super::*;

impl IveApp {
    pub(super) fn use_model(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.armed() {
            return;
        }

        self.pending = None;
        self.selected = Some(id.clone());
        let entry = with_store(&self.shared, |store| store.get(&id).cloned()).flatten();
        let has_params = entry.as_ref().is_some_and(|e| e.params.is_some());
        crate::logln!(
            "[ui] 切换当前模型 → {id}{}",
            if has_params { "（加载模型专属参数）" } else { "" }
        );
        self.message = None;
        self.edit_settings(
            |cfg| {
                cfg.current_model = id;
                if let Some(entry) = &entry {
                    entry.apply_to_config(cfg);
                }
            },
            true,
            cx,
        );
    }

    pub(super) fn remove_model(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.armed() {
            return;
        }

        if !matches!(&self.pending, Some(Pending::Delete(p)) if *p == id) {
            self.pending = Some(Pending::Delete(id));
            return self.note("再点一次「删除」确认，其它操作会取消", false, cx);
        }
        self.pending = None;
        let outcome = with_store(&self.shared, |store| {
            let warning = store.remove(&id)?;
            let config_error = self.shared.model_removed(&id).err();
            Ok::<_, anyhow::Error>((warning, config_error))
        });
        match outcome {
            Some(Ok((warning, config_error))) => {
                if self.selected.as_deref() == Some(id.as_str()) {
                    self.selected = None;
                }
                let mut text = "模型已从库中移除".to_string();
                let has_warning = warning.is_some() || config_error.is_some();
                if let Some(warning) = warning {
                    text.push_str(&format!(" · {warning}"));
                }
                if let Some(err) = config_error {
                    text.push_str(&format!(" · 保存配置失败：{err:#}"));
                }
                self.note(text, has_warning, cx);
            }
            Some(Err(err)) => self.note(format!("删除失败：{err}"), true, cx),
            None => self.note("模型库状态异常", true, cx),
        }
    }

    pub(super) fn toggle_class(&mut self, id: i32, cx: &mut Context<Self>) {
        if !self.armed() {
            return;
        }

        if let Ok(mut classes) = self.shared.classes.lock() {
            classes.toggle(id);
            let states = classes.states();
            drop(classes);
            self.shared.update_config(|saved| saved.class_filter = states);
            let _ = self.shared.persist();
        }
        cx.notify();
    }

    pub(super) fn class_batch(&mut self, action: ClassBatch, cx: &mut Context<Self>) {
        if !self.armed() {
            return;
        }

        let outcome: Option<(std::collections::BTreeMap<String, bool>, usize, usize)> = {
            match self.shared.classes.lock() {
                Ok(mut classes) => {
                    match action {
                        ClassBatch::All => classes.enable_all(),
                        ClassBatch::None => classes.disable_all(),
                        ClassBatch::Enemy => classes.enemy_only(),
                    }
                    Some((classes.states(), classes.enabled_count(), classes.len()))
                }
                Err(_) => None,
            }
        };

        match outcome {
            Some((states, enabled, total)) => {
                let empty = total == 0;
                self.shared.update_config(|saved| saved.class_filter = states);
                let _ = self.shared.persist();
                if empty {
                    self.note("当前模型没有类别信息：引擎加载模型后才有", true, cx);
                } else {
                    self.note(format!("类别已更新：启用 {enabled}/{total}"), false, cx);
                }
            }
            None => self.note("类别状态异常", true, cx),
        }
    }

    pub(super) fn refresh_classes(&mut self, cx: &mut Context<Self>) {
        let cfg = self.cfg.clone();
        let mut summary = None;
        if let Ok(mut classes) = self.shared.classes.lock() {
            classes.apply_states(&cfg.class_filter);
            summary = Some((classes.enabled_count(), classes.len()));
        }
        if let Some((enabled, total)) = summary {
            if let Ok(mut status) = self.shared.status.lock() {
                status.class_enabled = enabled;
                status.class_total = total;
            }
            self.note(format!("已重新应用类别开关：启用 {enabled}/{total}"), false, cx);
        } else {
            self.note("类别状态异常", true, cx);
        }
    }
}
