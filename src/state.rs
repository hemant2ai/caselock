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
pub struct AddItemParams {
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToggleItemParams {
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetModeParams {
    pub mode: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyParams {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionRequest {
    pub expected_seq: Option<u64>,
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
        if let Some(exp) = req.expected_seq {
            if exp != self.seq {
                return Err(ActionError::Conflict(format!(
                    "Stale expected_seq {exp} (current seq is {}). Fetch GET /state and retry.",
                    self.seq
                )));
            }
        }

        let action_name = req.action.as_str();
        if !self.allowed_actions.iter().any(|a| a == action_name) {
            return Err(ActionError::Conflict(format!(
                "Action '{action_name}' is not allowed in mode '{:?}'. Allowed: {:?}",
                self.mode, self.allowed_actions
            )));
        }

        let params_val = if req.params.is_null() { json!({}) } else { req.params };

        match action_name {
            "add_item" => {
                let p: AddItemParams = serde_json::from_value(params_val)
                    .map_err(|e| ActionError::BadRequest(format!("Invalid params for add_item: {e}")))?;
                let title = p.title.trim();
                if title.is_empty() || title.len() > 120 {
                    return Err(ActionError::BadRequest(
                        "'params.title' must be a non-empty string (<= 120 chars).".to_string(),
                    ));
                }
                let id = format!("item-{}", self.seq + 1);
                self.items.push(WorkItem {
                    id,
                    title: title.to_string(),
                    done: false,
                });
            }
            "toggle_item" => {
                let p: ToggleItemParams = serde_json::from_value(params_val)
                    .map_err(|e| ActionError::BadRequest(format!("Invalid params for toggle_item: {e}")))?;
                let item = self
                    .items
                    .iter_mut()
                    .find(|it| it.id == p.id)
                    .ok_or_else(|| ActionError::BadRequest(format!("Unknown item id '{}'.", p.id)))?;
                item.done = !item.done;
            }
            "set_mode" => {
                let p: SetModeParams = serde_json::from_value(params_val)
                    .map_err(|e| ActionError::BadRequest(format!("Invalid params for set_mode: {e}")))?;
                self.mode = match p.mode.as_str() {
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
                let _: EmptyParams = serde_json::from_value(params_val)
                    .map_err(|e| ActionError::BadRequest(format!("Invalid params for reset: {e}")))?;
                self.items.clear();
                self.mode = Mode::Draft;
            }
            other => {
                return Err(ActionError::BadRequest(format!("Unknown action '{other}'.")));
            }
        }

        self.seq += 1;
        self.last_action = Some(action_name.to_string());
        self.recompute_allowed();
        Ok(json!(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_transitions_and_optimistic_seq() {
        let mut st = AppState::new();
        assert_eq!(st.seq, 0);

        let r1: ActionRequest = serde_json::from_value(json!({
            "expected_seq": 0,
            "action": "add_item",
            "params": {"title": "Verify schema"}
        }))
        .unwrap();
        st.apply(r1).unwrap();
        assert_eq!(st.seq, 1);

        // Stale expected_seq must fail with Conflict
        let stale: ActionRequest = serde_json::from_value(json!({
            "expected_seq": 0,
            "action": "toggle_item",
            "params": {"id": "item-1"}
        }))
        .unwrap();
        assert!(matches!(st.apply(stale), Err(ActionError::Conflict(_))));

        // Extra unknown field inside params must fail with BadRequest
        let bad_extra: ActionRequest = serde_json::from_value(json!({
            "action": "add_item",
            "params": {"title": "Valid", "extra": true}
        }))
        .unwrap();
        assert!(matches!(st.apply(bad_extra), Err(ActionError::BadRequest(_))));

        // Lock state -> add_item fails with Conflict
        let lock: ActionRequest = serde_json::from_value(json!({
            "action": "set_mode",
            "params": {"mode": "locked"}
        }))
        .unwrap();
        st.apply(lock).unwrap();
        let blocked: ActionRequest = serde_json::from_value(json!({
            "action": "add_item",
            "params": {"title": "Should fail"}
        }))
        .unwrap();
        assert!(matches!(st.apply(blocked), Err(ActionError::Conflict(_))));
    }
}
