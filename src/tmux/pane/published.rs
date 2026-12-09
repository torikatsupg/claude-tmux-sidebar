/// The values of the pane options `@cts_session_id`, `@cts_status` and `@cts_tool`; empty when unset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Published {
    pub session_id: String,
    pub status: String,
    pub tool: String,
}

impl From<[String; 3]> for Published {
    fn from([session_id, status, tool]: [String; 3]) -> Self {
        Self {
            session_id,
            status,
            tool,
        }
    }
}
