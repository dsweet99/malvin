use crate::agent_process::model_fallback_reason;
use crate::config::model_id::ParsedModel;
use crate::config::model_list::ModelList;
use crate::model_blacklist::{all_blacklisted, all_blacklisted_error, blacklist, is_blacklisted};

pub struct ModelFallback<'a> {
    models: &'a ModelList,
    list: Vec<&'a ParsedModel>,
    index: usize,
}

impl<'a> ModelFallback<'a> {
    pub fn start(models: &'a ModelList) -> Result<Self, String> {
        let list: Vec<&ParsedModel> = models.iter().collect();
        let index = next_usable(&list, 0).ok_or_else(|| all_blacklisted_error(models))?;
        Ok(Self {
            models,
            list,
            index,
        })
    }

    #[must_use]
    pub fn current(&self) -> &'a ParsedModel {
        self.list[self.index]
    }

    pub fn after_failure(&mut self, error: String) -> Result<(), String> {
        let model = self.current();
        let Some(reason) = model_fallback_reason(&error) else {
            return Err(error);
        };
        if reason.blacklists_model() {
            blacklist(model);
            crate::output::print_log_warning(&format!(
                "{} is blacklisted for the rest of this run: {error}",
                model.canonical()
            ));
        }
        if all_blacklisted(self.models) {
            return Err(format!(
                "{}; last error: {error}",
                all_blacklisted_error(self.models)
            ));
        }
        let next = next_usable(&self.list, self.index + 1).ok_or_else(|| error.clone())?;
        crate::output::print_log_warning(&format!(
            "{} failed due to {}; switching to {}: {error}",
            model.canonical(),
            reason.reason(),
            self.list[next].canonical(),
        ));
        self.index = next;
        Ok(())
    }
}

fn next_usable(list: &[&ParsedModel], from: usize) -> Option<usize> {
    (from..list.len()).find(|&index| !is_blacklisted(list[index]))
}

#[cfg(test)]
#[path = "model_fallback_tests.rs"]
mod tests;
