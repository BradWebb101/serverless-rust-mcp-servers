use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

// MCP Protocol structures
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct McpRequest {
    pub jsonrpc: String,
    pub id: Option<Value>,
    pub method: String,
    pub params: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct McpResponse {
    pub jsonrpc: String,
    pub id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<McpError>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct McpError {
    pub code: i32,
    pub message: String,
    pub data: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct ToolCall {
    pub name: String,
    pub arguments: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Tool {
    pub name: String,
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub struct Implementation {
    pub name: String,
    pub version: String,
}

// Session information structure
#[derive(Debug, Clone, PartialEq)]
pub struct SessionInfo {
    pub session_id: String,
    pub user_preferences: HashMap<String, Value>,
}

// Trait for HTTP client abstraction (for testing)
#[async_trait::async_trait]
pub trait HttpClient: Send + Sync {
    async fn get(&self, url: &str) -> Result<Value, String>;
}

// Real HTTP client implementation
pub struct RealHttpClient {
    client: reqwest::Client,
}

impl RealHttpClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait::async_trait]
impl HttpClient for RealHttpClient {
    async fn get(&self, url: &str) -> Result<Value, String> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        if !response.status().is_success() {
            return Err(format!("API returned status: {}", response.status()));
        }

        let json: Value = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse JSON: {}", e))?;

        Ok(json)
    }
}

// Main MCP Lambda server struct
#[derive(Clone)]
pub struct MCPLambdaServer<T: HttpClient> {
    pub sessions: Arc<Mutex<HashMap<String, SessionInfo>>>,
    pub client: Arc<T>,
}

impl<T: HttpClient> MCPLambdaServer<T> {
    pub fn new(client: T) -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            client: Arc::new(client),
        }
    }

    pub async fn get_session_info(&self, session_id: &str) -> Option<SessionInfo> {
        let sessions = self.sessions.lock().await;
        sessions.get(session_id).cloned()
    }

    pub fn get_info(&self) -> Implementation {
        Implementation {
            name: "Product Search MCP Server".to_string(),
            version: "1.0.0".to_string(),
        }
    }

    pub fn list_tools(&self) -> Vec<Tool> {
        vec![
            Tool {
                name: "search_products".to_string(),
                description: "Search for products by name".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "query": {
                            "type": "string",
                            "description": "Search query for products"
                        },
                        "limit": {
                            "type": "number",
                            "description": "Maximum number of results (default: 10)"
                        }
                    },
                    "required": ["query"]
                }),
            },
            Tool {
                name: "filter_by_price_range".to_string(),
                description: "Filter products by price range".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "min_price": {
                            "type": "number",
                            "description": "Minimum price"
                        },
                        "max_price": {
                            "type": "number",
                            "description": "Maximum price"
                        }
                    },
                    "required": ["min_price", "max_price"]
                }),
            },
            Tool {
                name: "search_by_category".to_string(),
                description: "Search products by category".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "category": {
                            "type": "string",
                            "description": "Product category to search in"
                        }
                    },
                    "required": ["category"]
                }),
            },
            Tool {
                name: "get_categories".to_string(),
                description: "Get all available product categories".to_string(),
                input_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
            },
        ]
    }

    // Search products by name
    pub async fn search_products(&self, query: &str, limit: Option<u32>) -> Result<Value, String> {
        let api_url = format!(
            "https://dummyjson.com/products/search?q={}&limit={}",
            query,
            limit.unwrap_or(10)
        );

        self.client.get(&api_url).await
    }

    // Filter products by price range
    pub async fn filter_by_price_range(
        &self,
        min_price: f64,
        max_price: f64,
    ) -> Result<Value, String> {
        if min_price < 0.0 || max_price < 0.0 || min_price > max_price {
            return Err("Invalid price range. Min and max must be non-negative, and min must be <= max".to_string());
        }

        let api_url = "https://dummyjson.com/products?limit=100";
        let mut json = self.client.get(api_url).await?;

        let products = json
            .get_mut("products")
            .ok_or_else(|| "Invalid API response format".to_string())?
            .as_array_mut()
            .ok_or_else(|| "Products is not an array".to_string())?;

        products.retain(|product| {
            if let Some(price) = product.get("price").and_then(|p| p.as_f64()) {
                price >= min_price && price <= max_price
            } else {
                false
            }
        });

        Ok(json)
    }

    // Search products by category
    pub async fn search_by_category(&self, category: &str) -> Result<Value, String> {
        let api_url = format!("https://dummyjson.com/products/category/{}", category);
        self.client.get(&api_url).await
    }

    // Get product categories
    pub async fn get_categories(&self) -> Result<Value, String> {
        let api_url = "https://dummyjson.com/products/categories";
        let json = self.client.get(api_url).await?;

        let categories = json
            .as_array()
            .ok_or_else(|| "Invalid API response format".to_string())?
            .iter()
            .map(|category| {
                json!({
                    "name": category.get("name").unwrap_or(&Value::String("Unknown".to_string())),
                    "slug": category.get("slug").unwrap_or(&Value::String("unknown".to_string())),
                    "url": category.get("url").unwrap_or(&Value::String("".to_string()))
                })
            })
            .collect::<Vec<_>>();

        Ok(json!({ "categories": categories }))
    }

    pub async fn call_tool(&self, tool_call: ToolCall) -> Result<Value, String> {
        match tool_call.name.as_str() {
            "search_products" => {
                let query = tool_call
                    .arguments
                    .get("query")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "Missing required parameter: query".to_string())?;
                
                let limit = tool_call
                    .arguments
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32);

                self.search_products(query, limit).await
            }
            "filter_by_price_range" => {
                let min_price = tool_call
                    .arguments
                    .get("min_price")
                    .and_then(|v| v.as_f64())
                    .ok_or_else(|| "Missing required parameter: min_price".to_string())?;
                
                let max_price = tool_call
                    .arguments
                    .get("max_price")
                    .and_then(|v| v.as_f64())
                    .ok_or_else(|| "Missing required parameter: max_price".to_string())?;

                self.filter_by_price_range(min_price, max_price).await
            }
            "search_by_category" => {
                let category = tool_call
                    .arguments
                    .get("category")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "Missing required parameter: category".to_string())?;

                self.search_by_category(category).await
            }
            "get_categories" => {
                self.get_categories().await
            }
            _ => {
                Err(format!("Unknown tool: {}", tool_call.name))
            }
        }
    }

    pub async fn handle_mcp_request(&self, request: McpRequest) -> McpResponse {
        let response = match request.method.as_str() {
            "initialize" => {
                let info = self.get_info();
                McpResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: Some(json!({
                        "protocolVersion": "2024-11-05",
                        "serverInfo": {
                            "name": info.name,
                            "version": info.version
                        },
                        "capabilities": {
                            "tools": {}
                        }
                    })),
                    error: None,
                }
            }
            "tools/list" => {
                let tools = self.list_tools();
                McpResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: Some(json!({ "tools": tools })),
                    error: None,
                }
            }
            "tools/call" => {
                if let Some(params) = request.params {
                    match serde_json::from_value::<ToolCall>(params) {
                        Ok(tool_call) => {
                            match self.call_tool(tool_call).await {
                                Ok(result) => {
                                    McpResponse {
                                        jsonrpc: "2.0".to_string(),
                                        id: request.id,
                                        result: Some(json!({
                                            "content": [{
                                                "type": "text",
                                                "text": serde_json::to_string_pretty(&result).unwrap_or_else(|_| "Error serializing result".to_string())
                                            }],
                                            "isError": false
                                        })),
                                        error: None,
                                    }
                                },
                                Err(error_msg) => {
                                    McpResponse {
                                        jsonrpc: "2.0".to_string(),
                                        id: request.id,
                                        result: None,
                                        error: Some(McpError {
                                            code: -32000,
                                            message: error_msg,
                                            data: None,
                                        }),
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            McpResponse {
                                jsonrpc: "2.0".to_string(),
                                id: request.id,
                                result: None,
                                error: Some(McpError {
                                    code: -32602,
                                    message: format!("Invalid params: {}", e),
                                    data: None,
                                }),
                            }
                        }
                    }
                } else {
                    McpResponse {
                        jsonrpc: "2.0".to_string(),
                        id: request.id,
                        result: None,
                        error: Some(McpError {
                            code: -32602,
                            message: "Invalid params: missing params".to_string(),
                            data: None,
                        }),
                    }
                }
            }
            _method => {
                McpResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: None,
                    error: Some(McpError {
                        code: -32601,
                        message: "Method not found".to_string(),
                        data: None,
                    }),
                }
            }
        };
        
        response
    }
}

pub type RealMCPServer = MCPLambdaServer<RealHttpClient>;

impl RealMCPServer {
    pub fn new_real() -> Self {
        Self::new(RealHttpClient::new())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use async_trait::async_trait;
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use std::sync::Arc;
    use tokio::sync::Mutex;

    // Mock HTTP client for testing
    #[derive(Clone)]
    pub struct MockHttpClient {
        responses: Arc<Mutex<HashMap<String, Result<Value, String>>>>,
    }

    impl MockHttpClient {
        pub fn new() -> Self {
            Self {
                responses: Arc::new(Mutex::new(HashMap::new())),
            }
        }

        pub async fn set_response(&self, url: String, response: Result<Value, String>) {
            let mut responses = self.responses.lock().await;
            responses.insert(url, response);
        }
    }

    #[async_trait]
    impl HttpClient for MockHttpClient {
        async fn get(&self, url: &str) -> Result<Value, String> {
            let responses = self.responses.lock().await;
            responses
                .get(url)
                .unwrap_or(&Err("URL not mocked".to_string()))
                .clone()
        }
    }

    type TestServer = MCPLambdaServer<MockHttpClient>;

    fn create_test_server() -> TestServer {
        TestServer::new(MockHttpClient::new())
    }

    mod protocol_structures {
        use super::*;

        #[test]
        fn test_mcp_request_serialization() {
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(1)),
                method: "initialize".to_string(),
                params: Some(json!({})),
            };

            let serialized = serde_json::to_string(&request).unwrap();
            let deserialized: McpRequest = serde_json::from_str(&serialized).unwrap();
            assert_eq!(request, deserialized);
        }

        #[test]
        fn test_mcp_response_serialization() {
            let response = McpResponse {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(1)),
                result: Some(json!({"test": "data"})),
                error: None,
            };

            let serialized = serde_json::to_string(&response).unwrap();
            let deserialized: McpResponse = serde_json::from_str(&serialized).unwrap();
            assert_eq!(response, deserialized);
        }

        #[test]
        fn test_mcp_error_serialization() {
            let error = McpError {
                code: -32601,
                message: "Method not found".to_string(),
                data: Some(json!({"additional": "info"})),
            };

            let serialized = serde_json::to_string(&error).unwrap();
            let deserialized: McpError = serde_json::from_str(&serialized).unwrap();
            assert_eq!(error, deserialized);
        }

        #[test]
        fn test_tool_call_serialization() {
            let mut arguments = HashMap::new();
            arguments.insert("query".to_string(), json!("test"));
            arguments.insert("limit".to_string(), json!(10));

            let tool_call = ToolCall {
                name: "search_products".to_string(),
                arguments,
            };

            let serialized = serde_json::to_string(&tool_call).unwrap();
            let deserialized: ToolCall = serde_json::from_str(&serialized).unwrap();
            assert_eq!(tool_call, deserialized);
        }
    }

    mod server_info {
        use super::*;

        #[test]
        fn test_server_info() {
            let server = create_test_server();
            let info = server.get_info();

            assert_eq!(info.name, "Product Search MCP Server");
            assert_eq!(info.version, "1.0.0");
        }

        #[test]
        fn test_list_tools() {
            let server = create_test_server();
            let tools = server.list_tools();

            assert_eq!(tools.len(), 4);
            
            let tool_names: Vec<String> = tools.iter().map(|t| t.name.clone()).collect();
            assert!(tool_names.contains(&"search_products".to_string()));
            assert!(tool_names.contains(&"filter_by_price_range".to_string()));
            assert!(tool_names.contains(&"search_by_category".to_string()));
            assert!(tool_names.contains(&"get_categories".to_string()));

            // Verify tool schemas
            let search_tool = tools.iter().find(|t| t.name == "search_products").unwrap();
            assert!(search_tool.input_schema["properties"]["query"].is_object());
            assert_eq!(search_tool.input_schema["required"], json!(["query"]));
        }
    }

    mod session_management {
        use super::*;

        #[tokio::test]
        async fn test_session_info_storage() {
            let server = create_test_server();
            
            // Initially no session
            assert!(server.get_session_info("test-session").await.is_none());

            // Add session
            let session_info = SessionInfo {
                session_id: "test-session".to_string(),
                user_preferences: HashMap::new(),
            };

            {
                let mut sessions = server.sessions.lock().await;
                sessions.insert("test-session".to_string(), session_info.clone());
            }

            // Verify session exists
            let retrieved = server.get_session_info("test-session").await;
            assert!(retrieved.is_some());
            assert_eq!(retrieved.unwrap().session_id, "test-session");
        }
    }

    mod product_operations {
        use super::*;

        #[tokio::test]
        async fn test_search_products_success() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [
                    {"id": 1, "title": "Test Product", "price": 99.99}
                ],
                "total": 1
            });

            server.client.set_response(
                "https://dummyjson.com/products/search?q=test&limit=10".to_string(),
                Ok(mock_response.clone())
            ).await;

            let result = server.search_products("test", None).await;
            assert!(result.is_ok());
            assert_eq!(result.unwrap(), mock_response);
        }

        #[tokio::test]
        async fn test_search_products_with_limit() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [
                    {"id": 1, "title": "Test Product", "price": 99.99}
                ],
                "total": 1
            });

            server.client.set_response(
                "https://dummyjson.com/products/search?q=laptop&limit=5".to_string(),
                Ok(mock_response.clone())
            ).await;

            let result = server.search_products("laptop", Some(5)).await;
            assert!(result.is_ok());
        }

        #[tokio::test]
        async fn test_search_products_http_error() {
            let server = create_test_server();
            
            server.client.set_response(
                "https://dummyjson.com/products/search?q=fail&limit=10".to_string(),
                Err("HTTP request failed: Network error".to_string())
            ).await;

            let result = server.search_products("fail", None).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("HTTP request failed"));
        }

        #[tokio::test]
        async fn test_filter_by_price_range_success() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [
                    {"id": 1, "title": "Cheap Product", "price": 15.0},
                    {"id": 2, "title": "Expensive Product", "price": 150.0},
                    {"id": 3, "title": "Mid Product", "price": 25.0}
                ]
            });

            server.client.set_response(
                "https://dummyjson.com/products?limit=100".to_string(),
                Ok(mock_response)
            ).await;

            let result = server.filter_by_price_range(10.0, 30.0).await;
            assert!(result.is_ok());
            
            let filtered = result.unwrap();
            let products = filtered["products"].as_array().unwrap();
            assert_eq!(products.len(), 2); // Only products within price range
            
            for product in products {
                let price = product["price"].as_f64().unwrap();
                assert!(price >= 10.0 && price <= 30.0);
            }
        }

        #[tokio::test]
        async fn test_filter_by_price_range_invalid_range() {
            let server = create_test_server();

            // Test negative min price
            let result = server.filter_by_price_range(-10.0, 100.0).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Invalid price range"));

            // Test negative max price
            let result = server.filter_by_price_range(10.0, -100.0).await;
            assert!(result.is_err());

            // Test min > max
            let result = server.filter_by_price_range(100.0, 50.0).await;
            assert!(result.is_err());
        }

        #[tokio::test]
        async fn test_search_by_category_success() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [
                    {"id": 1, "title": "Smartphone", "category": "smartphones"}
                ],
                "total": 1
            });

            server.client.set_response(
                "https://dummyjson.com/products/category/smartphones".to_string(),
                Ok(mock_response.clone())
            ).await;

            let result = server.search_by_category("smartphones").await;
            assert!(result.is_ok());
            assert_eq!(result.unwrap(), mock_response);
        }

        #[tokio::test]
        async fn test_get_categories_success() {
            let server = create_test_server();
            let mock_response = json!([
                {"name": "Smartphones", "slug": "smartphones", "url": "/smartphones"},
                {"name": "Laptops", "slug": "laptops", "url": "/laptops"}
            ]);

            server.client.set_response(
                "https://dummyjson.com/products/categories".to_string(),
                Ok(mock_response)
            ).await;

            let result = server.get_categories().await;
            assert!(result.is_ok());
            
            let categories = result.unwrap();
            assert!(categories["categories"].is_array());
            assert_eq!(categories["categories"].as_array().unwrap().len(), 2);
        }
    }

    mod tool_execution {
        use super::*;

        #[tokio::test]
        async fn test_call_search_products_tool() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [{"id": 1, "title": "Test"}],
                "total": 1
            });

            server.client.set_response(
                "https://dummyjson.com/products/search?q=phone&limit=10".to_string(),
                Ok(mock_response.clone())
            ).await;

            let mut arguments = HashMap::new();
            arguments.insert("query".to_string(), json!("phone"));

            let tool_call = ToolCall {
                name: "search_products".to_string(),
                arguments,
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_ok());
            assert_eq!(result.unwrap(), mock_response);
        }

        #[tokio::test]
        async fn test_call_filter_by_price_range_tool() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [
                    {"id": 1, "title": "Product", "price": 50.0}
                ]
            });

            server.client.set_response(
                "https://dummyjson.com/products?limit=100".to_string(),
                Ok(mock_response)
            ).await;

            let mut arguments = HashMap::new();
            arguments.insert("min_price".to_string(), json!(40.0));
            arguments.insert("max_price".to_string(), json!(60.0));

            let tool_call = ToolCall {
                name: "filter_by_price_range".to_string(),
                arguments,
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_ok());
        }

        #[tokio::test]
        async fn test_call_unknown_tool() {
            let server = create_test_server();
            
            let tool_call = ToolCall {
                name: "unknown_tool".to_string(),
                arguments: HashMap::new(),
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Unknown tool"));
        }

        #[tokio::test]
        async fn test_call_tool_missing_required_param() {
            let server = create_test_server();
            
            let tool_call = ToolCall {
                name: "search_products".to_string(),
                arguments: HashMap::new(), // Missing required "query" param
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Missing required parameter: query"));
        }
    }

    mod mcp_protocol {
        use super::*;

        #[tokio::test]
        async fn test_handle_initialize_request() {
            let server = create_test_server();
            
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(1)),
                method: "initialize".to_string(),
                params: Some(json!({})),
            };

            let response = server.handle_mcp_request(request).await;
            
            assert_eq!(response.jsonrpc, "2.0");
            assert_eq!(response.id, Some(json!(1)));
            assert!(response.error.is_none());
            assert!(response.result.is_some());
            
            let result = response.result.unwrap();
            assert_eq!(result["protocolVersion"], "2024-11-05");
            assert_eq!(result["serverInfo"]["name"], "Product Search MCP Server");
            assert_eq!(result["serverInfo"]["version"], "1.0.0");
        }

        #[tokio::test]
        async fn test_handle_tools_list_request() {
            let server = create_test_server();
            
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(2)),
                method: "tools/list".to_string(),
                params: None,
            };

            let response = server.handle_mcp_request(request).await;
            
            assert_eq!(response.jsonrpc, "2.0");
            assert_eq!(response.id, Some(json!(2)));
            assert!(response.error.is_none());
            
            let result = response.result.unwrap();
            let tools = result["tools"].as_array().unwrap();
            assert_eq!(tools.len(), 4);
        }

        #[tokio::test]
        async fn test_handle_tools_call_request() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [{"id": 1, "title": "Test"}],
                "total": 1
            });

            server.client.set_response(
                "https://dummyjson.com/products/search?q=test&limit=10".to_string(),
                Ok(mock_response)
            ).await;

            let params = json!({
                "name": "search_products",
                "arguments": {
                    "query": "test"
                }
            });

            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(3)),
                method: "tools/call".to_string(),
                params: Some(params),
            };

            let response = server.handle_mcp_request(request).await;
            
            assert_eq!(response.jsonrpc, "2.0");
            assert_eq!(response.id, Some(json!(3)));
            assert!(response.error.is_none());
            
            let result = response.result.unwrap();
            assert_eq!(result["isError"], false);
            assert!(result["content"].is_array());
        }

        #[tokio::test]
        async fn test_handle_tools_call_with_error() {
            let server = create_test_server();
            
            let params = json!({
                "name": "search_products",
                "arguments": {} // Missing required "query"
            });

            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(4)),
                method: "tools/call".to_string(),
                params: Some(params),
            };

            let response = server.handle_mcp_request(request).await;
            
            assert_eq!(response.jsonrpc, "2.0");
            assert_eq!(response.id, Some(json!(4)));
            assert!(response.result.is_none());
            assert!(response.error.is_some());
            
            let error = response.error.unwrap();
            assert_eq!(error.code, -32000);
            assert!(error.message.contains("Missing required parameter"));
        }

        #[tokio::test]
        async fn test_handle_invalid_method() {
            let server = create_test_server();
            
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(5)),
                method: "invalid_method".to_string(),
                params: None,
            };

            let response = server.handle_mcp_request(request).await;
            
            assert_eq!(response.jsonrpc, "2.0");
            assert_eq!(response.id, Some(json!(5)));
            assert!(response.result.is_none());
            assert!(response.error.is_some());
            
            let error = response.error.unwrap();
            assert_eq!(error.code, -32601);
            assert_eq!(error.message, "Method not found");
        }

        #[tokio::test]
        async fn test_handle_tools_call_missing_params() {
            let server = create_test_server();
            
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(6)),
                method: "tools/call".to_string(),
                params: None, // Missing params
            };

            let response = server.handle_mcp_request(request).await;
            
            assert!(response.error.is_some());
            let error = response.error.unwrap();
            assert_eq!(error.code, -32602);
            assert!(error.message.contains("Invalid params: missing params"));
        }

        #[tokio::test]
        async fn test_handle_tools_call_invalid_params() {
            let server = create_test_server();
            
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(7)),
                method: "tools/call".to_string(),
                params: Some(json!("invalid_params")), // Invalid format
            };

            let response = server.handle_mcp_request(request).await;
            
            assert!(response.error.is_some());
            let error = response.error.unwrap();
            assert_eq!(error.code, -32602);
            assert!(error.message.contains("Invalid params"));
        }
    }

    mod edge_cases {
        use super::*;

        #[tokio::test]
        async fn test_price_filtering_with_missing_price_field() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [
                    {"id": 1, "title": "Product with price", "price": 25.0},
                    {"id": 2, "title": "Product without price"},
                    {"id": 3, "title": "Product with null price", "price": null}
                ]
            });

            server.client.set_response(
                "https://dummyjson.com/products?limit=100".to_string(),
                Ok(mock_response)
            ).await;

            let result = server.filter_by_price_range(20.0, 30.0).await;
            assert!(result.is_ok());
            
            let filtered = result.unwrap();
            let products = filtered["products"].as_array().unwrap();
            assert_eq!(products.len(), 1); // Only product with valid price in range
        }

        #[tokio::test]
        async fn test_categories_with_missing_fields() {
            let server = create_test_server();
            let mock_response = json!([
                {"name": "Complete Category", "slug": "complete", "url": "/complete"},
                {"slug": "missing-name", "url": "/missing-name"},
                {"name": "Missing URL", "slug": "missing-url"},
                {} // Completely empty category
            ]);

            server.client.set_response(
                "https://dummyjson.com/products/categories".to_string(),
                Ok(mock_response)
            ).await;

            let result = server.get_categories().await;
            assert!(result.is_ok());
            
            let categories = result.unwrap();
            let cat_array = categories["categories"].as_array().unwrap();
            assert_eq!(cat_array.len(), 4);
            
            // Verify fallback values are applied
            for category in cat_array {
                assert!(category["name"].is_string());
                assert!(category["slug"].is_string());
                assert!(category["url"].is_string());
            }
        }

        #[tokio::test]
        async fn test_filter_by_price_range_malformed_response() {
            let server = create_test_server();
            let mock_response = json!({
                "products": "not_an_array"
            });

            server.client.set_response(
                "https://dummyjson.com/products?limit=100".to_string(),
                Ok(mock_response)
            ).await;

            let result = server.filter_by_price_range(10.0, 30.0).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Products is not an array"));
        }

        #[tokio::test]
        async fn test_filter_by_price_range_missing_products_field() {
            let server = create_test_server();
            let mock_response = json!({
                "items": []
            });

            server.client.set_response(
                "https://dummyjson.com/products?limit=100".to_string(),
                Ok(mock_response)
            ).await;

            let result = server.filter_by_price_range(10.0, 30.0).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Invalid API response format"));
        }

        #[tokio::test]
        async fn test_get_categories_invalid_response_format() {
            let server = create_test_server();
            let mock_response = json!({
                "categories": [] // Should be an array at root, not nested
            });

            server.client.set_response(
                "https://dummyjson.com/products/categories".to_string(),
                Ok(mock_response)
            ).await;

            let result = server.get_categories().await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Invalid API response format"));
        }

        #[tokio::test]
        async fn test_price_filtering_boundary_values() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [
                    {"id": 1, "title": "Exact Min", "price": 10.0},
                    {"id": 2, "title": "Exact Max", "price": 30.0},
                    {"id": 3, "title": "Just Below", "price": 9.99},
                    {"id": 4, "title": "Just Above", "price": 30.01}
                ]
            });

            server.client.set_response(
                "https://dummyjson.com/products?limit=100".to_string(),
                Ok(mock_response)
            ).await;

            let result = server.filter_by_price_range(10.0, 30.0).await;
            assert!(result.is_ok());
            
            let filtered = result.unwrap();
            let products = filtered["products"].as_array().unwrap();
            assert_eq!(products.len(), 2); // Only exact min and max values
        }
    }

    mod http_client_tests {
        use super::*;

        #[tokio::test]
        async fn test_real_http_client_creation() {
            let _client = RealHttpClient::new();
            // Just verify it can be created without panicking
            assert!(true);
        }

        #[tokio::test]
        async fn test_real_mcp_server_creation() {
            let server = RealMCPServer::new_real();
            let info = server.get_info();
            assert_eq!(info.name, "Product Search MCP Server");
            assert_eq!(info.version, "1.0.0");
        }
    }

    mod comprehensive_tool_testing {
        use super::*;

        #[tokio::test]
        async fn test_search_by_category_tool() {
            let server = create_test_server();
            let mock_response = json!({
                "products": [{"id": 1, "title": "Smartphone"}],
                "total": 1
            });

            server.client.set_response(
                "https://dummyjson.com/products/category/electronics".to_string(),
                Ok(mock_response.clone())
            ).await;

            let mut arguments = HashMap::new();
            arguments.insert("category".to_string(), json!("electronics"));

            let tool_call = ToolCall {
                name: "search_by_category".to_string(),
                arguments,
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_ok());
            assert_eq!(result.unwrap(), mock_response);
        }

        #[tokio::test]
        async fn test_get_categories_tool() {
            let server = create_test_server();
            let mock_response = json!([
                {"name": "Electronics", "slug": "electronics", "url": "/electronics"}
            ]);

            server.client.set_response(
                "https://dummyjson.com/products/categories".to_string(),
                Ok(mock_response)
            ).await;

            let tool_call = ToolCall {
                name: "get_categories".to_string(),
                arguments: HashMap::new(),
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_ok());
            
            let categories = result.unwrap();
            assert!(categories["categories"].is_array());
        }

        #[tokio::test]
        async fn test_call_tool_with_search_by_category_missing_param() {
            let server = create_test_server();
            
            let tool_call = ToolCall {
                name: "search_by_category".to_string(),
                arguments: HashMap::new(), // Missing "category" param
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Missing required parameter: category"));
        }

        #[tokio::test]
        async fn test_call_tool_with_filter_by_price_range_missing_min() {
            let server = create_test_server();
            
            let mut arguments = HashMap::new();
            arguments.insert("max_price".to_string(), json!(100.0));

            let tool_call = ToolCall {
                name: "filter_by_price_range".to_string(),
                arguments, // Missing "min_price"
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Missing required parameter: min_price"));
        }

        #[tokio::test]
        async fn test_call_tool_with_filter_by_price_range_missing_max() {
            let server = create_test_server();
            
            let mut arguments = HashMap::new();
            arguments.insert("min_price".to_string(), json!(10.0));

            let tool_call = ToolCall {
                name: "filter_by_price_range".to_string(),
                arguments, // Missing "max_price"
            };

            let result = server.call_tool(tool_call).await;
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("Missing required parameter: max_price"));
        }
    }

    mod session_edge_cases {
        use super::*;

        #[tokio::test]
        async fn test_session_info_with_preferences() {
            let server = create_test_server();
            
            let mut preferences = HashMap::new();
            preferences.insert("theme".to_string(), json!("dark"));
            preferences.insert("limit".to_string(), json!(20));
            
            let session_info = SessionInfo {
                session_id: "session-with-prefs".to_string(),
                user_preferences: preferences.clone(),
            };

            {
                let mut sessions = server.sessions.lock().await;
                sessions.insert("session-with-prefs".to_string(), session_info.clone());
            }

            let retrieved = server.get_session_info("session-with-prefs").await;
            assert!(retrieved.is_some());
            let session = retrieved.unwrap();
            assert_eq!(session.session_id, "session-with-prefs");
            assert_eq!(session.user_preferences.len(), 2);
            assert_eq!(session.user_preferences["theme"], json!("dark"));
        }

        #[tokio::test]
        async fn test_multiple_sessions() {
            let server = create_test_server();
            
            let session1 = SessionInfo {
                session_id: "session1".to_string(),
                user_preferences: HashMap::new(),
            };
            
            let session2 = SessionInfo {
                session_id: "session2".to_string(),
                user_preferences: HashMap::new(),
            };

            {
                let mut sessions = server.sessions.lock().await;
                sessions.insert("session1".to_string(), session1);
                sessions.insert("session2".to_string(), session2);
            }

            assert!(server.get_session_info("session1").await.is_some());
            assert!(server.get_session_info("session2").await.is_some());
            assert!(server.get_session_info("nonexistent").await.is_none());
        }
    }

    mod protocol_edge_cases {
        use super::*;

        #[tokio::test]
        async fn test_mcp_request_with_null_id() {
            let server = create_test_server();
            
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: None, // Null ID
                method: "initialize".to_string(),
                params: Some(json!({})),
            };

            let response = server.handle_mcp_request(request).await;
            
            assert_eq!(response.jsonrpc, "2.0");
            assert_eq!(response.id, None);
            assert!(response.error.is_none());
            assert!(response.result.is_some());
        }

        #[tokio::test]
        async fn test_mcp_request_with_string_id() {
            let server = create_test_server();
            
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!("string-id")),
                method: "tools/list".to_string(),
                params: None,
            };

            let response = server.handle_mcp_request(request).await;
            
            assert_eq!(response.jsonrpc, "2.0");
            assert_eq!(response.id, Some(json!("string-id")));
            assert!(response.error.is_none());
        }

        #[tokio::test]
        async fn test_tools_call_with_network_failure() {
            let server = create_test_server();
            
            server.client.set_response(
                "https://dummyjson.com/products/search?q=network-fail&limit=10".to_string(),
                Err("HTTP request failed: connection timeout".to_string())
            ).await;

            let params = json!({
                "name": "search_products",
                "arguments": {
                    "query": "network-fail"
                }
            });

            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(99)),
                method: "tools/call".to_string(),
                params: Some(params),
            };

            let response = server.handle_mcp_request(request).await;
            
            assert!(response.error.is_some());
            let error = response.error.unwrap();
            assert_eq!(error.code, -32000);
            assert!(error.message.contains("connection timeout"));
        }
    }

    mod serialization_edge_cases {
        use super::*;

        #[test]
        fn test_session_info_serialization() {
            let mut preferences = HashMap::new();
            preferences.insert("key".to_string(), json!("value"));
            
            let session = SessionInfo {
                session_id: "test".to_string(),
                user_preferences: preferences,
            };
            
            // Should be clonable and comparable
            let cloned = session.clone();
            assert_eq!(session, cloned);
        }

        #[test]
        fn test_implementation_serialization() {
            let impl_info = Implementation {
                name: "Test Server".to_string(),
                version: "2.0.0".to_string(),
            };
            
            let serialized = serde_json::to_string(&impl_info).unwrap();
            let deserialized: Implementation = serde_json::from_str(&serialized).unwrap();
            assert_eq!(impl_info, deserialized);
        }

        #[test]
        fn test_tool_serialization() {
            let tool = Tool {
                name: "test_tool".to_string(),
                description: "A test tool".to_string(),
                input_schema: json!({"type": "object", "properties": {}}),
            };
            
            let serialized = serde_json::to_string(&tool).unwrap();
            let deserialized: Tool = serde_json::from_str(&serialized).unwrap();
            assert_eq!(tool, deserialized);
        }

        #[test]
        fn test_mcp_response_with_error_only() {
            let response = McpResponse {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(1)),
                result: None,
                error: Some(McpError {
                    code: -32700,
                    message: "Parse error".to_string(),
                    data: None,
                }),
            };

            let serialized = serde_json::to_string(&response).unwrap();
            let deserialized: McpResponse = serde_json::from_str(&serialized).unwrap();
            assert_eq!(response, deserialized);
        }
    }

    // Additional coverage tests for remaining uncovered lines
    mod coverage_completion {
        use super::*;

        #[tokio::test]
        async fn test_real_http_client_construction() {
            let client = RealHttpClient::new();
            // Test that we can construct the client successfully
            // The client field is private but we can test it was constructed
            assert!(std::mem::size_of_val(&client) > 0);
        }

        #[tokio::test]
        async fn test_mcp_lambda_server_generic_construction() {
            let mock_client = MockHttpClient::new();
            let server = MCPLambdaServer::new(mock_client);
            
            // Test that server is constructed correctly
            assert!(server.sessions.lock().await.is_empty());
        }

        #[tokio::test]
        async fn test_session_info_field_access() {
            let mut preferences = HashMap::new();
            preferences.insert("theme".to_string(), json!("dark"));
            
            let session = SessionInfo {
                session_id: "test-session".to_string(),
                user_preferences: preferences,
            };

            // Test field access
            assert_eq!(session.session_id, "test-session");
            assert!(session.user_preferences.contains_key("theme"));
        }

        #[tokio::test]
        async fn test_tool_struct_comprehensive() {
            let tool = Tool {
                name: "test_tool".to_string(),
                description: "A test tool".to_string(),
                input_schema: json!({"type": "object", "properties": {}}),
            };

            // Test all fields
            assert_eq!(tool.name, "test_tool");
            assert_eq!(tool.description, "A test tool");
            assert_eq!(tool.input_schema["type"], "object");
            
            // Test Clone, PartialEq
            let cloned = tool.clone();
            assert_eq!(tool, cloned);
        }

        #[tokio::test]
        async fn test_implementation_struct() {
            let impl_info = Implementation {
                name: "rust-mcp".to_string(),
                version: "0.1.0".to_string(),
            };

            // Test field access and derives
            assert_eq!(impl_info.name, "rust-mcp");
            assert_eq!(impl_info.version, "0.1.0");
            
            let cloned = impl_info.clone();
            assert_eq!(impl_info, cloned);
        }

        #[tokio::test]
        async fn test_mcp_request_comprehensive() {
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(42)),
                method: "test_method".to_string(),
                params: Some(json!({"test": "value"})),
            };

            // Test all fields
            assert_eq!(request.jsonrpc, "2.0");
            assert_eq!(request.id, Some(json!(42)));
            assert_eq!(request.method, "test_method");
            assert!(request.params.is_some());
            
            // Test derives
            let cloned = request.clone();
            assert_eq!(request, cloned);
            
            let serialized = serde_json::to_string(&request).unwrap();
            let deserialized: McpRequest = serde_json::from_str(&serialized).unwrap();
            assert_eq!(request, deserialized);
        }

        #[tokio::test]
        async fn test_tool_call_comprehensive() {
            let mut arguments = HashMap::new();
            arguments.insert("param1".to_string(), json!("value1"));
            arguments.insert("param2".to_string(), json!("value2"));
            
            let tool_call = ToolCall {
                name: "test_tool".to_string(),
                arguments,
            };

            // Test field access
            assert_eq!(tool_call.name, "test_tool");
            assert_eq!(tool_call.arguments.get("param1").unwrap(), "value1");
            assert_eq!(tool_call.arguments.get("param2").unwrap(), "value2");
            
            // Test derives
            let cloned = tool_call.clone();
            assert_eq!(tool_call, cloned);
        }

        #[test]
        fn test_debug_formatting() {
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!(1)),
                method: "test".to_string(),
                params: None,
            };

            let debug_str = format!("{:?}", request);
            assert!(debug_str.contains("McpRequest"));
            assert!(debug_str.contains("jsonrpc"));
        }

        #[tokio::test]
        async fn test_session_operations() {
            let mock_client = MockHttpClient::new();
            let server = MCPLambdaServer::new(mock_client);
            
            // Test session storage
            let session_id = "test-session";
            let result = server.get_session_info(session_id).await;
            assert!(result.is_none());
            
            // Add session
            {
                let mut sessions = server.sessions.lock().await;
                sessions.insert(session_id.to_string(), SessionInfo {
                    session_id: session_id.to_string(),
                    user_preferences: HashMap::new(),
                });
            }
            
            let result = server.get_session_info(session_id).await;
            assert!(result.is_some());
            assert_eq!(result.unwrap().session_id, session_id);
        }
    }
}
