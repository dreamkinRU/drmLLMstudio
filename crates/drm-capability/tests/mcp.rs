use drm_capability::{
    call_allowed, validate_client_against_server, validate_server_contract, CapabilityError,
    McpClientContract, McpMessage, McpServerContract, McpToolSpec, Scope, ScopeSet,
};

fn server() -> McpServerContract {
    McpServerContract {
        server_id: "demo-server".into(),
        version: "1.0".into(),
        tools: vec![
            McpToolSpec {
                name: "fs.read".into(),
                description: "read".into(),
                input_schema: vec![],
                required_capability: "fs.read".into(),
                scopes: ScopeSet::from_scopes([Scope::Mcp, Scope::Read]),
            },
            McpToolSpec {
                name: "fs.write".into(),
                description: "write".into(),
                input_schema: vec![],
                required_capability: "fs.write".into(),
                scopes: ScopeSet::from_scopes([Scope::Mcp, Scope::Write]),
            },
        ],
        required_scopes: ScopeSet::single(Scope::Mcp),
    }
}

#[test]
fn server_contract_validation() {
    validate_server_contract(&server()).unwrap();
    let mut bad = server();
    bad.tools[0].scopes = ScopeSet::single(Scope::Read); // missing mcp scope
    assert!(matches!(
        validate_server_contract(&bad),
        Err(CapabilityError::McpContract(_))
    ));
    let mut dup = server();
    dup.tools.push(dup.tools[0].clone());
    assert!(matches!(
        validate_server_contract(&dup),
        Err(CapabilityError::McpContract(_))
    ));
}

#[test]
fn client_must_be_subset_of_server() {
    let server = server();
    let client = McpClientContract {
        client_id: "demo-client".into(),
        server_id: "demo-server".into(),
        allowed_tools: vec!["fs.read".into()],
        scopes: ScopeSet::single(Scope::Mcp),
        full_access: false,
    };
    validate_client_against_server(&client, &server).unwrap();

    let mut foreign_tool = client.clone();
    foreign_tool.allowed_tools = vec!["fs.write".into(), "unknown.tool".into()];
    assert!(matches!(
        validate_client_against_server(&foreign_tool, &server),
        Err(CapabilityError::McpContract(_))
    ));

    let mut wrong_server = client.clone();
    wrong_server.server_id = "other".into();
    assert!(validate_client_against_server(&wrong_server, &server).is_err());

    let mut excess_scopes = client.clone();
    excess_scopes.scopes = ScopeSet::from_scopes([Scope::Mcp, Scope::Network]);
    assert!(matches!(
        validate_client_against_server(&excess_scopes, &server),
        Err(CapabilityError::McpContract(_))
    ));
}

#[test]
fn call_allowed_requires_mcp_scope_and_explicit_tool_or_toggle() {
    let server = server();
    let client = McpClientContract {
        client_id: "c".into(),
        server_id: "demo-server".into(),
        allowed_tools: vec!["fs.read".into()],
        scopes: ScopeSet::single(Scope::Mcp),
        full_access: false,
    };
    validate_client_against_server(&client, &server).unwrap();
    assert!(call_allowed(&client, "fs.read"));
    assert!(!call_allowed(&client, "fs.write"));

    let mut full = client.clone();
    full.full_access = true;
    assert!(call_allowed(&full, "fs.write"));

    let mut no_mcp = client.clone();
    no_mcp.scopes = ScopeSet::single(Scope::Read);
    assert!(!call_allowed(&no_mcp, "fs.read"));
}

#[test]
fn mcp_message_envelope_roundtrips() {
    let msg = McpMessage::Request {
        id: 1,
        method: "tools/call".into(),
        params: serde_json::json!({"name": "fs.read"}),
    };
    let raw = serde_json::to_string(&msg).unwrap();
    let back: McpMessage = serde_json::from_str(&raw).unwrap();
    assert_eq!(msg, back);
}
