use rust_mcp::*;
use serde_json::json;

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[tokio::test]
    async fn test_mcp_server_integration_initialize() {
        // Test the MCP server directly since Lambda runtime testing is complex
        let server = RealMCPServer::new_real();
        
        let request = McpRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: "initialize".to_string(),
            params: Some(json!({})),
        };

        let response = server.handle_mcp_request(request).await;
        assert_eq!(response.jsonrpc, "2.0");
        assert!(response.error.is_none());
        
        let result = response.result.unwrap();
        assert_eq!(result["protocolVersion"], "2024-11-05");
        assert_eq!(result["serverInfo"]["name"], "Product Search MCP Server");
    }

    #[tokio::test]
    async fn test_mcp_server_integration_tools_list() {
        let server = RealMCPServer::new_real();
        
        let request = McpRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(2)),
            method: "tools/list".to_string(),
            params: None,
        };

        let response = server.handle_mcp_request(request).await;
        assert_eq!(response.jsonrpc, "2.0");
        assert!(response.error.is_none());
        
        let result = response.result.unwrap();
        let tools = result["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 4);
        
        let tool_names: Vec<String> = tools.iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        
        assert!(tool_names.contains(&"search_products".to_string()));
        assert!(tool_names.contains(&"filter_by_price_range".to_string()));
        assert!(tool_names.contains(&"search_by_category".to_string()));
        assert!(tool_names.contains(&"get_categories".to_string()));
    }

    #[tokio::test]
    async fn test_mcp_server_integration_invalid_method() {
        let server = RealMCPServer::new_real();
        
        let request = McpRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(3)),
            method: "nonexistent_method".to_string(),
            params: None,
        };

        let response = server.handle_mcp_request(request).await;
        assert_eq!(response.jsonrpc, "2.0");
        assert!(response.result.is_none());
        assert!(response.error.is_some());
        
        let error = response.error.unwrap();
        assert_eq!(error.code, -32601);
        assert_eq!(error.message, "Method not found");
    }

    #[test]
    fn test_request_response_json_compatibility() {
        // Test that our MCP structures are compatible with expected JSON formats
        let request_json = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let parsed: Result<McpRequest, _> = serde_json::from_str(request_json);
        assert!(parsed.is_ok());

        let response = McpResponse {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            result: Some(json!({"test": "data"})),
            error: None,
        };

        let serialized = serde_json::to_string(&response).unwrap();
        assert!(serialized.contains(r#""jsonrpc":"2.0""#));
        assert!(serialized.contains(r#""id":1"#));
    }

    #[test] 
    fn test_error_response_json_format() {
        let error_response = McpResponse {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            result: None,
            error: Some(McpError {
                code: -32601,
                message: "Method not found".to_string(),
                data: Some(json!("Additional error info")),
            }),
        };

        let serialized = serde_json::to_string(&error_response).unwrap();
        assert!(serialized.contains(r#""code":-32601"#));
        assert!(serialized.contains(r#""message":"Method not found""#));
    }

    #[test]
    fn test_tool_call_json_format() {
        let mut arguments = std::collections::HashMap::new();
        arguments.insert("query".to_string(), json!("test search"));
        arguments.insert("limit".to_string(), json!(10));
        
        let tool_call = ToolCall {
            name: "search_products".to_string(),
            arguments,
        };

        let serialized = serde_json::to_string(&tool_call).unwrap();
        assert!(serialized.contains(r#""name":"search_products""#));
        assert!(serialized.contains(r#""query":"test search""#));
        assert!(serialized.contains(r#""limit":10"#));
    }
}
