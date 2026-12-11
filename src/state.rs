use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Draft,
    Review,
    Locked,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkItem {
    pub id: String,
    pub title: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    pub version: u32,
    pub seq: u64,
    pub mode: Mode,
    pub items: Vec<WorkItem>,
    pub last_action: Option<String>,
    pub allowed_actions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionRequest {
    pub action: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug)]
pub enum ActionError {
    BadRequest(String),
    Conflict(String),
}

impl AppState {
    pub fn new() -> Self {
        let mut s = Self {
            version: 1,
            seq: 0,
            mode: Mode::Draft,
            items: Vec::new(),
            last_action: None,
            allowed_actions: Vec::new(),
        };
        s.recompute_allowed();
        s
    }

    pub fn recompute_allowed(&mut self) {
        self.allowed_actions = match self.mode {
            Mode::Draft => vec![
                "add_item".to_string(),
                "toggle_item".to_string(),
                "set_mode".to_string(),
                "reset".to_string(),
            ],
            Mode::Review => vec![
                "toggle_item".to_string(),
                "set_mode".to_string(),
                "reset".to_string(),
            ],
            Mode::Locked => vec!["set_mode".to_string()],
        };
    }

    pub fn apply(&mut self, req: ActionRequest) -> Result<Value, ActionError> {
        if !self.allowed_actions.iter().any(|a| a == &req.action) {
            return Err(ActionError::Conflict(format!(
                "Action '{}' is not allowed in mode '{:?}'. Allowed: {:?}",
                req.action, self.mode, self.allowed_actions
            )));
        }
        if !req.params.is_null() && !req.params.is_object() {
            return Err(ActionError::BadRequest("'params' must be a JSON object.".to_string()));
        }

        match req.action.as_str() {
            "add_item" => {
                let title = req
                    .params
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && s.len() <= 120)
                    .ok_or_else(|| ActionError::BadRequest("'params.title' must be a non-empty string (<= 120 chars).".to_string()))?;
                let id = format!("item-{}", self.seq + 1);
                self.items.push(WorkItem {
                    id,
                    title: title.to_string(),
                    done: false,
                });
            }
            "toggle_item" => {
                let id = req
                    .params
                    .get("id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ActionError::BadRequest("'params.id' must be a string.".to_string()))?;
                let item = self
                    .items
                    .iter_mut()
                    .find(|it| it.id == id)
                    .ok_or_else(|| ActionError::BadRequest(format!("Unknown item id '{id}'.")))?;
                item.done = !item.done;
            }
            "set_mode" => {
                let target = req
                    .params
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ActionError::BadRequest("'params.mode' must be 'draft', 'review', or 'locked'.".to_string()))?;
                self.mode = match target {
                    "draft" => Mode::Draft,
                    "review" => Mode::Review,
                    "locked" => Mode::Locked,
                    other => {
                        return Err(ActionError::BadRequest(format!(
                            "Invalid mode '{other}'. Expected draft | review | locked."
                        )))
                    }
                };
            }
            "reset" => {
                self.items.clear();
                self.mode = Mode::Draft;
            }
            other => {
                return Err(ActionError::BadRequest(format!("Unknown action '{other}'.")));
            }
        }

        self.seq += 1;
        self.last_action = Some(req.action);
        self.recompute_allowed();
        Ok(json!(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_transitions_and_preconditions() {
        let mut st = AppState::new();
        assert_eq!(st.seq, 0);

        // Add & toggle item in draft mode
        st.apply(ActionRequest {
            action: "add_item".into(),
            params: json!({"title": "Verify schema"}),
        })
        .unwrap();
        assert_eq!(st.items.len(), 1);
        assert_eq!(st.items[0].id, "item-1");

        st.apply(ActionRequest {
            action: "toggle_item".into(),
            params: json!({"id": "item-1"}),
        })
        .unwrap();
        assert!(st.items[0].done);

        // Lock state -> add_item must fail with Conflict
        st.apply(ActionRequest {
            action: "set_mode".into(),
            params: json!({"mode": "locked"}),
        })
        .unwrap();
        let err = st
            .apply(ActionRequest {
                action: "add_item".into(),
                params: json!({"title": "Should fail"}),
            })
            .unwrap_err();
        assert!(matches!(err, ActionError::Conflict(_)));
    }
}
