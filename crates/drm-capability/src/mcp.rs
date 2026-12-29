use crate::error::CapabilityError;
use crate::params::ParamSchema;
use crate::registry::valid_id;
use crate::scope::{Scope, ScopeSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// MCP contracts are message/type level only: no transport, no sockets.

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct McpToolSpec {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub input_schema: Vec<ParamSchema>,
    pub required_capability: String,
    #[serde(default)]
    pub scopes: ScopeSet,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct McpServerContract {
    pub server_id: String,
    pub version: String,
    #[serde(default)]
    pub tools: Vec<McpToolSpec>,
    #[serde(default)]
    pub required_scopes: ScopeSet,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct McpClientContract {
    pub client_id: String,
    pub server_id: String,
    /// Only a subset of the server's tools may be allowed.
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    #[serde(default)]
    pub scopes: ScopeSet,
    /// Full access is opt-in via the toggle contract; default false.
    #[serde(default)]
    pub full_access: bool,
}

/// JSON-RPC-shaped message envelope (contract, not a wire implementation).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "payload")]
pub enum McpMessage {
    Request {
        id: u64,
        method: String,
        params: Value,
    },
    Response {
        id: u64,
        result: Value,
    },
    Error {
        id: u64,
        code: i64,
        message: String,
    },
    Notification {
        method: String,
        params: Value,
    },
}

fn validate_tool_spec(tool: &McpToolSpec) -> Result<(), CapabilityError> {
    if !valid_id(&tool.name) || !valid_id(&tool.required_capability) {
        return Err(CapabilityError::McpContract(format!(
            "invalid tool id: {}",
            tool.name
        )));
    }
    if !tool.scopes.contains(Scope::Mcp) {
        return Err(CapabilityError::McpContract(format!(
            "tool {} must require the mcp scope",
            tool.name
        )));
    }
    Ok(())
}

pub fn validate_server_contract(server: &McpServerContract) -> Result<(), CapabilityError> {
    if !valid_id(&server.server_id) {
        return Err(CapabilityError::McpContract("server_id".into()));
    }
    let mut seen = std::collections::BTreeSet::new();
    for tool in &server.tools {
        validate_tool_spec(tool)?;
        if !seen.insert(tool.name.clone()) {
            return Err(CapabilityError::McpContract(format!(
                "duplicate tool {}",
                tool.name
            )));
        }
    }
    Ok(())
}

/// A client contract is valid against a server when its allowed tools are a
/// subset of the server's tools and its scopes are a subset of the server's
/// required scopes plus mcp.
pub fn validate_client_against_server(
    client: &McpClientContract,
    server: &McpServerContract,
) -> Result<(), CapabilityError> {
    validate_server_contract(server)?;
    if !valid_id(&client.client_id) {
        return Err(CapabilityError::McpContract("client_id".into()));
    }
    if client.server_id != server.server_id {
        return Err(CapabilityError::McpContract("server mismatch".into()));
    }
    let server_tool_names: std::collections::BTreeSet<&str> =
        server.tools.iter().map(|t| t.name.as_str()).collect();
    for tool_name in &client.allowed_tools {
        if !server_tool_names.contains(tool_name.as_str()) {
            return Err(CapabilityError::McpContract(format!(
                "tool not exposed: {tool_name}"
            )));
        }
    }
    let mut permitted = server.required_scopes.clone();
    permitted = ScopeSet::from_scopes(permitted.iter().chain([Scope::Mcp]));
    if !client.scopes.is_subset_of(&permitted) {
        return Err(CapabilityError::McpContract(
            "client scopes exceed server policy".into(),
        ));
    }
    Ok(())
}

/// Decide whether a client may call a tool: tool must be allowed explicitly
/// (or full access granted via the toggle) and the mcp scope must be present.
pub fn call_allowed(client: &McpClientContract, tool_name: &str) -> bool {
    client.scopes.contains(Scope::Mcp)
        && (client.full_access || client.allowed_tools.iter().any(|t| t == tool_name))
}
